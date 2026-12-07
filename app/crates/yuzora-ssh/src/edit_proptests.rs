//! Properties for b5c2abd0: a same-size save made within the clock's
//! granularity still changes the local copy's stamp.

use super::*;
use proptest::prelude::*;
use std::time::Duration;

fn two_saves() -> impl Strategy<Value = (Vec<u8>, Vec<u8>)> {
    (1usize..512).prop_flat_map(|n| (prop::collection::vec(any::<u8>(), n), prop::collection::vec(any::<u8>(), n)))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_same_size_save_at_the_same_clock_reading_still_changes_the_stamp((a, b) in two_saves()) {
        let dir = std::env::temp_dir().join(format!("yuzora-ssh-prop-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("copy");
        let when = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let save = |data: &[u8]| {
            std::fs::write(&path, data).unwrap();
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(when).unwrap();
            local_stamp(&path)
        };
        let first = save(&a);
        prop_assert_eq!(save(&a), first, "the same save is no change");
        let second = save(&b);
        std::fs::remove_dir_all(&dir).unwrap();
        prop_assert_eq!(first == second, a == b);
    }
}
