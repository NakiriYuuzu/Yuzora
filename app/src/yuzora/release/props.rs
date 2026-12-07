//! Properties for the fix to what counts as an installed release (see the test's note).

use super::*;
use proptest::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    // eaf5fe79: a folder is an install only with the package's list and nothing that isn't on it: an update swaps
    // and removes the whole folder, so a package unpacked over someone's folder (other files there) never is one,
    // and neither is a folder without the list (yuzora.png beside the program made one).
    #[test]
    fn an_install_is_a_folder_holding_just_its_package(
        listed in proptest::collection::btree_set("[a-z]{1,6}(\\.[a-z]{2,3})?", 0..5),
        present in proptest::collection::vec(any::<bool>(), 5),
        others in proptest::collection::btree_set("[A-Z]{1,6}", 0..3),
        has_list in any::<bool>(),
        png in any::<bool>(),
    ) {
        static RUN: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("yuzora-install-props-{}-{}", std::process::id(), RUN.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        if has_list {
            std::fs::write(dir.join(PACKAGE_LIST), listed.iter().map(|n| format!("{n}\n")).collect::<String>()).unwrap();
        }
        // Some of what the package put there (a folder may lack a file it lists), and files of someone else's.
        for (name, here) in listed.iter().zip(&present) {
            if *here {
                std::fs::write(dir.join(name), b"").unwrap();
            }
        }
        let mut unlisted = others.clone();
        if png {
            unlisted.insert("yuzora.png".to_owned());
        }
        unlisted.retain(|n| !listed.contains(n));
        for name in &unlisted {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let want = has_list && !listed.is_empty() && unlisted.is_empty();
        let got = is_install(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        prop_assert_eq!(got, want);
    }
}
