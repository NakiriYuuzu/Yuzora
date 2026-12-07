//! Invariants of what this crate runs (docs/beta2/research/invariants-security.md).

use super::*;

/// Every list of at most `max` items of `alphabet`.
fn lists<T: Clone>(alphabet: &[T], max: usize) -> Vec<Vec<T>> {
    let mut all = vec![vec![]];
    let mut last = all.clone();
    for _ in 0..max {
        last = last.iter().flat_map(|l| alphabet.iter().map(move |a| [l.clone(), vec![a.clone()]].concat())).collect();
        all.extend(last.iter().cloned());
    }
    all
}

#[test]
fn every_request_leaves_offline_whatever_it_set_itself() {
    // Bound: every list of at most 3 variables a request sets before
    // `offline`, of 3 names and 4 values (1,885 lists), here and on a machine.
    let pairs: Vec<(&str, &str)> = ["GIT_ALLOW_PROTOCOL", "GIT_NO_LAZY_FETCH", "PATH"].iter().flat_map(|k| ["", "1", "0", "ext"].map(|v| (*k, v))).collect();
    let all = lists(&pairs, 3);
    assert_eq!(all.len(), 1_885);
    for on in [None, Some("lab")] {
        for own in &all {
            let req = offline(own.iter().fold(ExecRequest::new("git", ["status"]).on(on), |r, (k, v)| r.env(*k, *v)));
            // Here, the variables are set in order (`Command::envs`): the last one wins.
            let last = |k: &str| req.env.iter().rev().find(|(key, _)| key == k).map(|(_, v)| v.clone());
            assert_eq!((last("GIT_ALLOW_PROTOCOL"), last("GIT_NO_LAZY_FETCH")), (Some(String::new()), Some("1".to_owned())), "{own:?}");
            // On a machine, hc gets them in the same order, `OFFLINE` after the request's own.
            if let Some(args) = remote::hc_exec_args(&req) {
                let sent: Vec<&String> = args.windows(2).filter(|w| w[0] == "--env").map(|w| &w[1]).collect();
                let last = |k: &str| sent.iter().rev().find(|e| e.starts_with(&format!("{k}="))).map(|e| e.as_str());
                assert_eq!((last("GIT_ALLOW_PROTOCOL"), last("GIT_NO_LAZY_FETCH")), (Some("GIT_ALLOW_PROTOCOL="), Some("GIT_NO_LAZY_FETCH=1")), "{own:?}");
            }
        }
    }
}
