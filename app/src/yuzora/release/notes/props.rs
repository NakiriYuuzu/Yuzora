//! Properties for the fix to which changelog entries the app shows (see the test's note).

use super::*;
use proptest::prelude::*;

/// Versions newest first, none twice.
fn newest_first(v: std::collections::BTreeSet<(u64, u64)>) -> Vec<String> {
    v.into_iter().rev().map(|(minor, patch)| format!("0.{minor}.{patch}")).collect()
}

fn entry(version: &str, date: &str, spotlight: bool) -> String {
    format!("## [{version}] - {date}\n{}- **Item.** Text.\n\n", if spotlight { "<!-- spotlight -->\n" } else { "" })
}

proptest! {
    // c1533348: CHANGELOG.md holds Yuzora's entries, then Herdr's, which number their own releases. The app shows
    // Yuzora's only: they run newest to oldest, and Herdr's start at the first version newer than the one above it,
    // even where Herdr has an entry of a number Yuzora also has (Herdr's 0.1.4 opened as Yuzora 0.1.4's notes).
    #[test]
    fn the_app_shows_yuzoras_entries_only(
        ours in proptest::collection::btree_set((0u64..3, 0u64..20), 1..6),
        theirs in proptest::collection::btree_set((0u64..3, 0u64..20), 0..6),
        above in (3u64..5, 0u64..20),
    ) {
        let ours = newest_first(ours);
        // Herdr's part starts newer than Yuzora's last entry, then runs newest to oldest, numbers shared or not.
        let mut theirs = newest_first(theirs);
        theirs.insert(0, format!("0.{}.{}", above.0, above.1));
        let text: String = ours.iter().map(|v| entry(v, "2026-11-26", false)).chain(theirs.iter().map(|v| entry(v, "2026-10-23", true))).collect();
        let shown = yuzoras(&text);
        prop_assert_eq!(shown.iter().map(|n| n.version.clone()).collect::<Vec<_>>(), ours);
        prop_assert!(shown.iter().all(|n| n.date == "2026-11-26" && !n.spotlight));
    }
}
