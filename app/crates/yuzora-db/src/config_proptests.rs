//! Properties of saved connections and where their passwords go.

use proptest::prelude::*;

use super::*;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() }
}

fn ssl_mode() -> impl Strategy<Value = SslMode> {
    prop_oneof![
        Just(SslMode::Disable),
        Just(SslMode::Prefer),
        Just(SslMode::Require),
        Just(SslMode::VerifyCa),
        Just(SslMode::VerifyFull),
    ]
}

fn engine() -> impl Strategy<Value = Engine> {
    prop_oneof![Just(Engine::Postgres), Just(Engine::Mssql), Just(Engine::Sqlite)]
}

fn connection() -> impl Strategy<Value = ConnectionConfig> {
    (
        engine(),
        "[a-c]{1,3}(\\.local)?",
        prop_oneof![Just(None), Just(Some(5432u16)), Just(Some(1433u16)), Just(Some(6432u16))],
        "[a-c]{1,3}",
        ssl_mode(),
        prop_oneof![Just(String::new()), Just("/a.pem".to_owned()), Just("/b.pem".to_owned())],
        prop_oneof![Just(String::new()), Just("SQLEXPRESS".to_owned())],
        prop_oneof![Just(None), Just(Some(SshTunnel { host: "jump".into() }))],
    )
        .prop_map(|(engine, host, port, user, ssl, ca_file, instance, ssh)| ConnectionConfig {
            id: "c1".into(),
            name: "n".into(),
            engine,
            host,
            port,
            user,
            ssl,
            ca_file,
            instance,
            ssh,
            ..ConnectionConfig::default()
        })
}

/// What an edit may do to a field: keep it, change only how it is written, or put another value there.
#[derive(Clone, Copy, Debug)]
enum Change {
    Keep,
    Spelling,
    Other,
}

fn change() -> impl Strategy<Value = Change> {
    prop_oneof![2 => Just(Change::Keep), 1 => Just(Change::Spelling), 1 => Just(Change::Other)]
}

/// `saved` edited field by field; `other` supplies the values an edit puts in.
fn edited(saved: &ConnectionConfig, other: &ConnectionConfig, changes: &[Change; 8]) -> ConnectionConfig {
    let mut e = saved.clone();
    // Cosmetic: never part of where the password goes.
    e.name = format!("{} (edited)", saved.name);
    e.database = "elsewhere".into();
    e.read_only = !saved.read_only;
    e.save_password = !saved.save_password;
    let respell = |s: &str| format!(" {} ", s.to_ascii_uppercase());
    match changes[0] {
        Change::Keep => {}
        Change::Spelling => e.host = respell(&saved.host),
        Change::Other => e.host = other.host.clone(),
    }
    match changes[1] {
        Change::Keep => {}
        Change::Spelling => e.port = Some(saved.port()).filter(|p| *p != 0),
        Change::Other => e.port = other.port,
    }
    if let Change::Other = changes[2] {
        e.user = other.user.clone();
    }
    match changes[3] {
        Change::Keep => {}
        Change::Spelling => e.instance = respell(&saved.instance),
        Change::Other => e.instance = other.instance.clone(),
    }
    if let Change::Other = changes[4] {
        e.ssh = other.ssh.clone();
    }
    if let Change::Other = changes[5] {
        e.engine = other.engine;
    }
    match changes[6] {
        Change::Keep => {}
        Change::Spelling => e.ca_file = format!(" {} ", saved.ca_file),
        Change::Other => e.ca_file = other.ca_file.clone(),
    }
    if let Change::Other = changes[7] {
        e.ssl = other.ssl;
    }
    e
}

/// One save of the connection: whether it saves its password, the password typed (if any), and
/// whether it now points at another server or login.
fn save_step() -> impl Strategy<Value = (bool, Option<String>, bool)> {
    (any::<bool>(), proptest::option::of("[a-z]{1,4}"), prop::bool::weighted(0.2))
}

proptest! {
    #![proptest_config(config())]

    /// 8b471a97, 0be6d2e8: a saved password goes only where it was saved for: the same engine,
    /// server, port, login, instance and tunnel, over TLS no weaker, checked against the same CA.
    #[test]
    fn a_saved_password_never_follows_an_edit_to_another_server_or_weaker_tls(
        saved in connection(),
        other in connection(),
        changes in proptest::array::uniform8(change()),
    ) {
        let e = edited(&saved, &other, &changes);
        let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
        if saved.password_may_follow(&e) {
            prop_assert_eq!(e.engine, saved.engine);
            prop_assert!(same(&e.host, &saved.host), "{:?} -> {:?}", saved.host, e.host);
            prop_assert_eq!(e.port(), saved.port());
            prop_assert_eq!(&e.user, &saved.user);
            prop_assert!(same(&e.instance, &saved.instance));
            prop_assert_eq!(&e.ssh, &saved.ssh);
            prop_assert!(e.ssl >= saved.ssl, "TLS went from {:?} to {:?}", saved.ssl, e.ssl);
            if matches!(saved.ssl, SslMode::VerifyCa | SslMode::VerifyFull) {
                prop_assert_eq!(e.ca_file.trim(), saved.ca_file.trim(), "another CA is trusted");
            }
        }
        // An edit that changes only how things are written, or the name, keeps the password.
        if changes.iter().all(|c| !matches!(c, Change::Other)) {
            prop_assert!(saved.password_may_follow(&e), "{:?} -> {:?}", saved, e);
        }
    }

    /// 8b471a97, 1a55c386, 8ca2de5c: whatever is saved in whatever order, the password the connection
    /// has is the last one typed (none once it was pointed elsewhere without one), it is in the store
    /// only while the connection saves passwords, and in this process only while it doesn't.
    #[test]
    fn a_password_is_where_save_password_says_and_gone_once_the_connection_moved(
        steps in proptest::collection::vec(save_step(), 1..12),
    ) {
        let store = MemoryStore::default();
        let mut unsaved = HashMap::new();
        let key = secret_key("c1");
        let mut expected: Option<String> = None;
        for (save_password, typed, moved) in steps {
            let shown = typed.clone();
            let c = ConnectionConfig { id: "c1".into(), save_password, ..ConnectionConfig::default() };
            keep_password(&store, &mut unsaved, &c, typed.as_deref(), moved).unwrap();
            match typed {
                Some(p) => expected = Some(p),
                None if moved => expected = None,
                None => {}
            }
            let stored = store.get(&key).unwrap();
            let has = unsaved.get("c1").cloned().or(stored.clone());
            prop_assert_eq!(&has, &expected, "save_password {} typed {:?} moved {}", save_password, shown, moved);
            if save_password {
                prop_assert!(!unsaved.contains_key("c1"), "a saved password also kept in memory");
            } else {
                prop_assert_eq!(stored, None, "saving is off, yet the store holds it");
            }
        }
    }

    /// bf41c37d: verify-ca trusts only the CA it is given, so a PostgreSQL connection without one is refused.
    #[test]
    fn verify_ca_without_a_ca_file_is_refused_however_blank_the_field_is(
        blank in "[ \\t]{0,4}",
        host in "[a-z]{1,8}",
    ) {
        let c = ConnectionConfig {
            name: "pg".into(),
            engine: Engine::Postgres,
            host,
            user: "app".into(),
            ssl: SslMode::VerifyCa,
            ca_file: blank,
            ..ConnectionConfig::default()
        };
        prop_assert!(c.validate().is_err());
        let with_ca = ConnectionConfig { ca_file: "/ca.pem".into(), ..c.clone() };
        prop_assert!(with_ca.validate().is_ok());
    }
}
