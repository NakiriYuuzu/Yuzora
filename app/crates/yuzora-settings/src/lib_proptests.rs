//! Properties for 88c48a34: a remote save past REMOTE_MAX answers too_big
//! before any command line is made.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_remote_save_past_remote_max_is_too_big_before_anything_runs(machine in "[a-z]{1,8}", extra in 1usize..4096, expected in prop::option::of("[a-z]{0,10}")) {
        let s = Save { machine: Some(machine), name: "rev".into(), text: "x".repeat(templates::REMOTE_MAX + extra), expected, previous: None };
        let answer = save_template(s);
        prop_assert_eq!(answer["code"].as_str(), Some("too_big"));
    }
}
