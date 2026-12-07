//! Properties for 5f278c25: hosts trusted at the same time are all recorded
//! (known_hosts is read, changed and written one writer at a time).

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn hosts_trusted_at_the_same_time_are_all_recorded(hosts in prop::collection::btree_set("[a-z]{1,8}\\.example", 2..10)) {
        let dir = std::env::temp_dir().join(format!("yuzora-ssh-prop-trust-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("known_hosts");
        let key = "AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl";
        let start = std::sync::Barrier::new(hosts.len());
        std::thread::scope(|s| {
            for h in &hosts {
                let (path, start) = (&path, &start);
                s.spawn(move || {
                    start.wait();
                    trust(path, h, 22, "ssh-ed25519", key).unwrap();
                });
            }
        });
        let recorded: std::collections::BTreeSet<String> = read_file(&path).into_iter().map(|l| l.patterns.clone()).collect();
        let _ = std::fs::remove_dir_all(&dir);
        prop_assert_eq!(recorded, hosts);
    }
}
