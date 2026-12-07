//! Properties of the query history: what never goes into it.

use proptest::prelude::*;

use super::*;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() }
}

/// SQL around a secret, from letters that spell no credential word.
fn plain() -> impl Strategy<Value = String> {
    "[a-k (),;=\\n]{0,12}"
}

/// A word that sets or carries a credential, in any case.
fn credential_word() -> impl Strategy<Value = String> {
    (
        prop_oneof![
            Just("password"),
            Just("passwd"),
            Just("pwd="),
            Just("pwd ="),
            Just("secret"),
            Just("identified by")
        ],
        proptest::collection::vec(any::<bool>(), 13),
    )
        .prop_map(|(w, upper)| w.chars().zip(upper).map(|(c, u)| if u { c.to_ascii_uppercase() } else { c }).collect())
}

/// A file of its own for one test, emptied for each case.
fn history_file(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yuzora-db-history-prop-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("db-history.json")
}

proptest! {
    #![proptest_config(config())]

    /// b58e9544: a statement that sets or carries a password or secret is never kept, and the file is
    /// readable by its owner only.
    #[test]
    fn a_statement_carrying_a_credential_never_reaches_the_file(
        before in plain(),
        word in credential_word(),
        after in plain(),
        secret in "[0-9]{6,10}",
    ) {
        let file = history_file("credential");
        record_at(&file, "a", "select 1", 1, true);
        let sql = format!("{before}{word} '{secret}'{after}");
        record_at(&file, "a", &sql, 1, true);
        let kept: Vec<String> = list_at(&file, "a").into_iter().map(|e| e.sql).collect();
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            std::fs::metadata(&file).map(|m| m.permissions().mode() & 0o777).unwrap_or(0)
        };
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        prop_assert_eq!(kept, vec!["select 1".to_owned()], "{:?} was kept", sql);
        prop_assert!(!text.contains(&secret));
        #[cfg(unix)]
        prop_assert_eq!(mode, 0o600);
    }

    /// 59009385: SQL holding a URL with a user (and perhaps a password or token) is left out; a URL
    /// without one is not, even with an `@` past its host.
    #[test]
    fn a_url_with_userinfo_marks_sql_as_carrying_credentials(
        scheme in "[a-k][a-k0-9+]{0,8}",
        user in "[A-Ka-k0-9_.~-]{1,8}",
        password in proptest::option::of("[A-Ka-k0-9_.~-]{1,8}"),
        host in "[a-k]{1,8}(\\.[a-k]{2,3})?(:[0-9]{2,5})?",
        tail in prop_oneof![Just(""), Just("/"), Just("/a?b=c"), Just("?q=a@b"), Just("/d@e")],
        quote in prop_oneof![Just("'"), Just("\""), Just(" ")],
    ) {
        let userinfo = match &password {
            Some(p) => format!("{user}:{p}@"),
            None => format!("{user}@"),
        };
        let with = format!("select f({quote}{scheme}://{userinfo}{host}{tail}{quote})");
        prop_assert!(carries_credentials(&with), "{}", with);
        let without = format!("select f({quote}{scheme}://{host}{tail}{quote})");
        prop_assert!(!carries_credentials(&without), "{}", without);
    }
}
