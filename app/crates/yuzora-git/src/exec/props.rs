//! Properties for the fixes that keep git in an open repo (see the test's note).

use super::*;
use proptest::prelude::*;

/// A folder name: sometimes with a \`:\` or \`;\`, which \`GIT_CEILING_DIRECTORIES\` is split at.
fn name() -> impl Strategy<Value = String> {
    "[a-z0-9 ._:;-]{1,6}".prop_filter("not . or ..", |n| n != "." && n != "..")
}

proptest! {
    // 637273ad, 3603dd15, c99ee295: an open repo's git is held in it by the folder above as its ceiling, and by
    // nothing else (a hook would inherit GIT_DIR or GIT_WORK_TREE). A folder above with a \`:\` or \`;\` in it (a
    // drive's own \`C:\` aside) can't be a ceiling, since git splits the list there: then no ceiling is set and every
    // command asks git first which repository it finds.
    #[test]
    fn an_open_repo_is_held_by_its_ceiling_or_asks_git(names in proptest::collection::vec(name(), 1..5), drive in any::<bool>(), trailing in any::<bool>(), top in any::<bool>(), on in proptest::option::of(Just("lab".to_owned()))) {
        let start = if drive { "C:/" } else { "/" };
        let root = format!("{start}{}{}", names.join("/"), if trailing { "/" } else { "" });
        let up = format!("{start}{}", names[..names.len() - 1].join("/"));
        let place = Place { top, on, ..Place::local(root.clone()) };
        let env = place.confine();
        prop_assert!(!env.iter().any(|(k, _)| k == "GIT_DIR" || k == "GIT_WORK_TREE"), "{:?}", env);
        let splits = up[if drive { 2 } else { 0 }..].contains([':', ';']);
        if !top {
            prop_assert!(env.is_empty() && !place.needs_git_check());
        } else if splits {
            prop_assert!(env.is_empty(), "{} above {}: {:?}", up, root, env);
            prop_assert!(place.needs_git_check());
        } else {
            prop_assert_eq!(env, vec![("GIT_CEILING_DIRECTORIES".to_owned(), up)]);
            prop_assert!(!place.needs_git_check());
        }
    }
}
