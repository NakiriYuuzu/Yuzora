//! Properties for 599b34e1 and ff4e71fc: off Windows, `~\\` is not the home
//! folder (a backslash is a name's own character there); `~/` is.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, failure_persistence: None, ..ProptestConfig::default() })]

    #[cfg(unix)]
    #[test]
    fn a_backslash_after_the_tilde_is_part_of_the_name_off_windows(name in "[a-z][a-z0-9_]{0,10}") {
        let home = std::env::temp_dir().join(format!("yuzora-ssh-prop-tilde-{}", std::process::id()));
        std::fs::create_dir_all(home.join(&name)).unwrap();
        let slash = list_local(&format!("~/{name}"), &home).map(|l| l.path);
        let backslash = list_local(&format!("~\\{name}"), &home).map(|l| l.path);
        let real = std::fs::canonicalize(home.join(&name)).unwrap().to_string_lossy().into_owned();
        let _ = std::fs::remove_dir_all(&home);
        prop_assert_eq!(slash.ok(), Some(real));
        prop_assert!(backslash.is_err(), "{:?}", backslash.ok());
    }
}
