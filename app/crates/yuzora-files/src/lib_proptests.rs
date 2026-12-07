//! Properties of the file listings the name search keeps (78d1debd), over
//! generated orders in which walks begin and end.

use std::time::Duration;

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

proptest! {
    #![proptest_config(config(256))]

    /// A listing that began later is kept, whatever order the walks end in:
    /// each walk gets back the freshest listing that has ended by then.
    #[test]
    fn a_listing_that_began_later_is_kept_whatever_order_the_walks_end_in(
        ends in Just((0..6u64).collect::<Vec<_>>()).prop_shuffle(),
    ) {
        let base = Instant::now();
        let key = ("/r".to_owned(), None, false);
        let mut cache = Listings::new();
        let mut newest: Option<u64> = None;
        for began in ends {
            let files = Arc::new(search::FileList {
                files: vec![began.to_string()],
                ..Default::default()
            });
            let at = base + Duration::from_millis(began);
            let got = keep_newest(&mut cache, key.clone(), at, files);
            newest = newest.max(Some(began));
            prop_assert_eq!(&got.files, &vec![newest.unwrap().to_string()]);
        }
        prop_assert_eq!(&cache[&key].1.files, &vec!["5".to_owned()]);
    }
}
