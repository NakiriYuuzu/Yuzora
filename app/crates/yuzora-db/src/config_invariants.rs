//! Invariants of where a saved password may go
//! (docs/beta2/research/invariants-security.md), over stated bounds.

use super::*;

fn config(engine: Engine, host: &str, port: Option<u16>, user: &str, instance: &str, ssh: Option<&str>, ssl: SslMode, ca: &str) -> ConnectionConfig {
    ConnectionConfig {
        id: "c1".into(),
        name: "n".into(),
        engine,
        host: host.into(),
        port,
        user: user.into(),
        instance: instance.into(),
        ssh: ssh.map(|h| SshTunnel { host: h.into() }),
        ssl,
        ca_file: ca.into(),
        ..Default::default()
    }
}

const SSL: [SslMode; 5] = [SslMode::Disable, SslMode::Prefer, SslMode::Require, SslMode::VerifyCa, SslMode::VerifyFull];

/// The server a connection reaches, as the engines open it: a PostgreSQL
/// host starting with `/` is a unix socket's folder (case counts on most
/// file systems), any other host a DNS name (case doesn't); the login as
/// sent (trimmed), the instance (SQL Server's names ignore case), the tunnel.
fn server(c: &ConnectionConfig) -> (Engine, String, u16, String, String, Option<SshTunnel>) {
    let host = c.host.trim();
    let host = if c.engine == Engine::Postgres && host.starts_with('/') { host.to_owned() } else { host.to_ascii_lowercase() };
    (c.engine, host, c.port(), c.user.trim().to_owned(), c.instance.trim().to_ascii_lowercase(), c.ssh.clone())
}

#[test]
fn a_saved_password_follows_only_to_the_server_it_was_saved_for() {
    // Bound: every pair of 2,880 configs (8,294,400 pairs): 2 engines, hosts
    // {h, H, " h", /s, /S}, ports {none, 5432, 1433}, users {u, U}, instances
    // {"", i, I}, tunnels {none, j}, 4 TLS modes, CA {"", a}.
    let mut all = Vec::new();
    for engine in [Engine::Postgres, Engine::Mssql] {
        for host in ["h", "H", " h", "/s", "/S"] {
            for port in [None, Some(5432), Some(1433)] {
                for user in ["u", "U"] {
                    for instance in ["", "i", "I"] {
                        for ssh in [None, Some("j")] {
                            for ssl in [SslMode::Disable, SslMode::Require, SslMode::VerifyCa, SslMode::VerifyFull] {
                                for ca in ["", "a"] {
                                    all.push(config(engine, host, port, user, instance, ssh, ssl, ca));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(all.len(), 2_880);
    for saved in &all {
        let reach = server(saved);
        let verifies = saved.ssl >= SslMode::VerifyCa;
        for edited in &all {
            if saved.password_may_follow(edited) {
                assert_eq!(reach, server(edited), "the password for {saved:?} would go to {edited:?}");
                assert!(edited.ssl >= saved.ssl && (!verifies || edited.ca_file.trim() == saved.ca_file.trim()), "{saved:?} -> {edited:?}");
            }
        }
    }
}

#[test]
fn edits_that_each_keep_the_password_never_add_up_to_one_that_wouldnt() {
    // `save` compares each edit with the one before: the relation must be
    // transitive (and reflexive). Bound: every triple of 180 PostgreSQL
    // configs (5,832,000): hosts {h, H, /s, /S}, ports {none, 5432, 1}, 5 TLS modes, CA {"", a, " a"}.
    let mut all = Vec::new();
    for host in ["h", "H", "/s", "/S"] {
        for port in [None, Some(5432), Some(1)] {
            for ssl in SSL {
                for ca in ["", "a", " a"] {
                    all.push(config(Engine::Postgres, host, port, "u", "", None, ssl, ca));
                }
            }
        }
    }
    assert_eq!(all.len(), 180);
    for a in &all {
        assert!(a.password_may_follow(a), "{a:?}");
        for b in all.iter().filter(|b| a.password_may_follow(b)) {
            for c in all.iter().filter(|c| b.password_may_follow(c)) {
                assert!(a.password_may_follow(c), "{a:?} -> {b:?} -> {c:?}");
            }
        }
    }
}

/// The password a connection would use: this session's, else the store's ([`password`]).
fn effective(store: &MemoryStore, unsaved: &HashMap<String, String>) -> Option<String> {
    unsaved.get("c1").cloned().or_else(|| store.get(&secret_key("c1")).unwrap())
}

#[test]
fn passwords_go_where_save_password_says_through_any_sequence_of_saves() {
    // Bound: every sequence of at most 4 saves (22,621), each of save
    // password on/off × password none/p1/p2 × moved or not, from each start
    // (nothing, a stored p0, a session-only p0).
    let ops: Vec<(bool, Option<&str>, bool)> = [true, false].iter().flat_map(|s| [None, Some("p1"), Some("p2")].iter().flat_map(move |p| [false, true].map(|m| (*s, *p, m)))).collect();
    let mut seqs: Vec<Vec<usize>> = vec![vec![]];
    let mut last = seqs.clone();
    for _ in 0..4 {
        last = last.iter().flat_map(|s| (0..ops.len()).map(move |o| [s.clone(), vec![o]].concat())).collect();
        seqs.extend(last.iter().cloned());
    }
    assert_eq!(seqs.len(), 22_621);
    for start in 0..3 {
        for seq in &seqs {
            let store = MemoryStore::default();
            let mut unsaved = HashMap::new();
            match start {
                1 => store.set(&secret_key("c1"), "p0").unwrap(),
                2 => drop(unsaved.insert("c1".to_owned(), "p0".to_owned())),
                _ => {}
            }
            for (step, &o) in seq.iter().enumerate() {
                let (save, password, moved) = ops[o];
                let before = effective(&store, &unsaved);
                let c = ConnectionConfig { id: "c1".into(), save_password: save, ..Default::default() };
                keep_password(&store, &mut unsaved, &c, password, moved).unwrap();
                let stored = store.get(&secret_key("c1")).unwrap();
                let now = effective(&store, &unsaved);
                let at = format!("start {start}, {:?} at {step}", seq.iter().map(|o| ops[*o]).collect::<Vec<_>>());
                assert!(!(stored.is_some() && unsaved.contains_key("c1")), "both kept: {at}");
                if !save {
                    assert_eq!(stored, None, "not saving, yet stored: {at}");
                } else {
                    assert!(!unsaved.contains_key("c1"), "saving, yet only in this session: {at}");
                }
                match (password, moved) {
                    (Some(p), _) => assert_eq!(now.as_deref(), Some(p), "{at}"),
                    (None, true) => assert_eq!(now, None, "moved, yet a password stays: {at}"),
                    (None, false) => assert_eq!(now, before, "an edit without a password changed it: {at}"),
                }
            }
        }
    }
}
