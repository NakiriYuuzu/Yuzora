//! Invariants of the engine's offline guard and of the transports a remote
//! command may use before trust (docs/beta2/research/invariants-security.md).

use super::*;

// The module is test-only already (its `mod` line says so); the items that
// start a program say it again for spawn.rs's audit, which reads each file alone.

/// Every list of at most `max` items of `alphabet`.
fn lists<T: Clone>(alphabet: &[T], max: usize) -> Vec<Vec<T>> {
    let mut all = vec![vec![]];
    let mut last = all.clone();
    for _ in 0..max {
        last = last.iter().flat_map(|l| alphabet.iter().map(move |a| [l.clone(), vec![a.clone()]].concat())).collect();
        all.extend(last.iter().cloned());
    }
    all
}

#[test]
fn guard_and_the_environment_agree_on_what_runs_offline() {
    // An untrusted folder, here and on a machine. Bound: every list of at
    // most 3 variables a command sets itself, of 3 names and 4 values (1,885 lists).
    let pairs: Vec<(&str, &str)> = ["GIT_ALLOW_PROTOCOL", "GIT_NO_LAZY_FETCH", "PATH"].iter().flat_map(|k| ["", "1", "0", "ext"].map(|v| (*k, v))).collect();
    let all = lists(&pairs, 3);
    assert_eq!(all.len(), 1_885);
    for on in [None, Some("lab".to_owned())] {
        let place = Place { on: on.clone(), ..Place::local("/nowhere/never-trusted") };
        for own in &all {
            let cmd = own.iter().fold(Git::read(["status"]), |cmd, (k, v)| cmd.env(*k, *v));
            let (cmd, guarded) = guard(&place, cmd);
            let guarded = guarded.expect("an untrusted folder is guarded");
            let env = crate::exec::environment(cmd.kind, on.is_some(), &cmd.env);
            let set = |k: &str| env.iter().filter(|(key, _)| key == k).map(|(_, v)| v.as_str()).collect::<Vec<_>>();
            let chose = |k: &str| own.iter().rev().find(|(key, _)| *key == k).map(|(_, v)| *v);
            // Each once (what hc gets as --env too), the command's own choice or offline.
            assert_eq!(set("GIT_ALLOW_PROTOCOL"), [chose("GIT_ALLOW_PROTOCOL").unwrap_or("")], "{own:?}");
            assert_eq!(set("GIT_NO_LAZY_FETCH"), [chose("GIT_NO_LAZY_FETCH").unwrap_or("1")], "{own:?}");
            // A helper git keeps out waits for trust unless the command itself chose to be offline.
            assert_eq!(guarded.listens, chose("GIT_ALLOW_PROTOCOL") != Some(""), "{own:?}");
            if on.is_some() {
                let args = crate::exec::hc_args(&place, &cmd);
                let sent = args.iter().filter(|a| a.starts_with("GIT_ALLOW_PROTOCOL=")).count();
                assert_eq!(sent, 1, "{args:?}");
            }
        }
    }
}

/// What the real git decides for transport `t` under the config in
/// `home`'s global file: allowed, or refused (not allowed, or git dies reading the config).
#[cfg(test)]
fn git_allows(home: &std::path::Path, bare: &str, t: &str, from_user: bool) -> bool {
    let url = match t {
        "file" => bare.to_owned(),
        "ssh" => "ssh://127.0.0.1:1/x".to_owned(),
        _ => format!("{t}://127.0.0.1:1/x"),
    };
    let out = std::process::Command::new("git")
        .args(["ls-remote", &url])
        .current_dir(home)
        .env("GIT_CONFIG_GLOBAL", home.join("config"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_PROTOCOL_FROM_USER", if from_user { "1" } else { "0" })
        .env("GIT_SSH_COMMAND", "false")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .env_remove("GIT_ALLOW_PROTOCOL")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    !(err.contains("not allowed") || err.contains("missing value") || err.contains("unknown value"))
}

#[cfg(test)]
#[test]
fn transports_before_trust_are_the_ones_git_allows() {
    // The person's protocol policy as git itself applies it. Bound: every
    // config of at most 2 lines of 3 keys and 4 values (always, never, user,
    // a key alone): 157 configs, each for file, ssh and https, from the
    // person or not, against `git ls-remote` (942 runs).
    let home = std::env::temp_dir().join(format!("yuzora-git-transports-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let bare = home.join("bare.git").to_string_lossy().into_owned();
    assert!(std::process::Command::new("git").args(["init", "-q", "--bare", &bare]).status().unwrap().success());
    let lines: Vec<(&str, Option<&str>)> = ["", "file", "ssh"].iter().flat_map(|p| [Some("always"), Some("never"), Some("user"), None].map(|v| (*p, v))).collect();
    let mut wrong = Vec::new();
    for config in lists(&lines, 2) {
        let text: String = config
            .iter()
            .map(|(p, v)| {
                let section = if p.is_empty() { "[protocol]".to_owned() } else { format!("[protocol \"{p}\"]") };
                match v {
                    Some(v) => format!("{section}\n\tallow = {v}\n"),
                    None => format!("{section}\n\tallow\n"),
                }
            })
            .collect();
        std::fs::write(home.join("config"), &text).unwrap();
        let listed = std::process::Command::new("git").args(["config", "--get-regexp", r"^protocol\."]).current_dir(&home).env("GIT_CONFIG_GLOBAL", home.join("config")).env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
        let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
        for from_user in [true, false] {
            let ours = transports(&listed, from_user);
            assert!(ours.split(':').filter(|t| !t.is_empty()).all(|t| OWN_TRANSPORTS.contains(&t)), "{ours}");
            for t in ["file", "ssh", "https"] {
                let (git, gate) = (git_allows(&home, &bare, t, from_user), ours.split(':').any(|o| o == t));
                if git != gate {
                    wrong.push(format!("{t} from_user={from_user} git={git} yuzora={gate} config={text:?}"));
                }
            }
        }
    }
    std::fs::remove_dir_all(&home).unwrap();
    assert!(wrong.is_empty(), "{} disagreements, first: {:#?}", wrong.len(), &wrong[..wrong.len().min(4)]);
}
