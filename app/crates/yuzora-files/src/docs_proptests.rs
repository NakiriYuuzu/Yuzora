//! Properties of how open documents follow a rename: what the fixes to it
//! restored, over generated paths.

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

fn segment() -> impl Strategy<Value = String> {
    "[a-zA-Z0-9 ._-]{1,6}"
}

fn path_of(parts: &[String]) -> String {
    parts.iter().map(|p| format!("/{p}")).collect()
}

proptest! {
    #![proptest_config(config(512))]

    /// eb9bd4ed, 0658536f, 7ff3e2c6: a rename of `from` moves a document at
    /// `from` or under it at a slash; a backslash separates only on this
    /// machine when it is Windows, never on a machine, whatever system this
    /// app runs on; a name that merely starts like `from` is not moved.
    #[test]
    fn a_rename_moves_only_what_is_under_it_at_a_separator_of_that_file_system(
        from in prop::collection::vec(segment(), 1..4).prop_map(|p| path_of(&p)),
        to in prop::collection::vec(segment(), 1..4).prop_map(|p| path_of(&p)),
        tail in segment(),
        on in prop::option::of("[a-z]{1,5}"),
        windows in any::<bool>(),
        glued in "[a-zA-Z0-9 ._-]",
    ) {
        let backslash = backslash_separates(on.as_deref(), windows);
        prop_assert_eq!(backslash, on.is_none() && windows);
        prop_assert_eq!(renamed(&from, &from, &to, backslash), Some(to.clone()));
        prop_assert_eq!(
            renamed(&format!("{from}/{tail}"), &from, &to, backslash),
            Some(format!("{to}/{tail}"))
        );
        prop_assert_eq!(renamed(&format!("{from}{glued}{tail}"), &from, &to, backslash), None);
        let under_backslash = renamed(&format!("{from}\\{tail}"), &from, &to, backslash);
        if on.is_some() || !windows {
            prop_assert_eq!(under_backslash, None);
        } else {
            prop_assert_eq!(under_backslash, Some(format!("{to}\\{tail}")));
        }
    }
}
