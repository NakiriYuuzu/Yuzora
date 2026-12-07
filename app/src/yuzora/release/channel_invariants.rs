//! Invariants of the update channel and of version order
//! (docs/beta2/research/invariants-security.md).

use super::*;
use serde_json::json;

/// Plausible versions: 5 cores × 13 pre-release parts (none among them).
fn versions() -> Vec<String> {
    let cores = ["0.0.1", "0.1.0", "0.1.1", "0.10.0", "1.0.0"];
    let pres = [None, Some("1"), Some("01"), Some("a"), Some("B"), Some("beta"), Some("beta.1"), Some("beta.2"), Some("beta.10"), Some("beta.a"), Some("beta.1.1"), Some("rc.1"), Some("18446744073709551616")];
    let all: Vec<String> = cores.iter().flat_map(|c| pres.iter().map(move |p| p.map_or(c.to_string(), |p| format!("{c}-{p}")))).collect();
    assert!(all.iter().all(|v| plausible(v)));
    all
}

#[test]
fn newer_is_a_strict_order_on_plausible_versions() {
    // Updates go only to a newer version: `newer` must never hold both ways
    // or loop. Bound: every triple of the 65 versions (274,625).
    let all = versions();
    assert_eq!(all.len(), 65);
    let newer = |a: &str, b: &str| crate::update::newer(a, b);
    let same = |a: &str, b: &str| !newer(a, b) && !newer(b, a);
    for a in &all {
        assert!(!newer(a, a), "{a}");
        for b in &all {
            assert!(!(newer(a, b) && newer(b, a)), "{a} {b}");
            for c in &all {
                if newer(a, b) && newer(b, c) {
                    assert!(newer(a, c), "{a} > {b} > {c}");
                }
                if same(a, b) && same(b, c) {
                    assert!(same(a, c), "{a} ~ {b} ~ {c}");
                }
            }
        }
    }
}

#[test]
fn a_beta_build_follows_stable_whatever_the_settings() {
    // Bound: 10 settings sections × 6 running versions × 65 release versions, pre-release or not.
    let sections = [json!(null), json!({}), json!({"channel": "beta"}), json!({"channel": "stable"}), json!({"channel": "BETA"}), json!({"channel": " beta"}), json!({"channel": 1}), json!({"channel": null}), json!(["beta"]), json!("beta")];
    for settings in &sections {
        for running in ["0.1.0", "0.1.4", "1.0.0", "0.1.0-beta.2", "0.1.5-rc.1", "2.0.0-a"] {
            let channel = Channel::chosen_from(settings, running);
            if running.contains('-') {
                assert_eq!(channel, Channel::Stable, "{running} {settings}");
            } else {
                assert_eq!(channel == Channel::Beta, settings.get("channel").and_then(|c| c.as_str()) == Some("beta"), "{running} {settings}");
            }
            for v in versions() {
                for pre in [false, true] {
                    if channel == Channel::Stable && channel.takes(&v, pre) {
                        assert!(!pre && !v.contains('-'), "{v} on stable");
                    }
                }
            }
        }
    }
}

fn listed(version: &str, draft: bool, pre: bool, assets: bool) -> Value {
    let url = |n: &str| format!("https://github.com/NakiriYuuzu/Yuzora/releases/download/v{version}/{n}");
    let assets = if assets { json!([{ "name": MANIFEST, "browser_download_url": url(MANIFEST) }, { "name": SIGNATURE, "browser_download_url": url(SIGNATURE) }]) } else { json!([]) };
    json!({ "tag_name": format!("v{version}"), "draft": draft, "prerelease": pre, "assets": assets })
}

#[test]
fn the_pick_is_the_newest_eligible_release_in_any_order() {
    // Bound: 3,000 seeded random lists of up to 8 releases (65 versions,
    // draft or not, pre-release or not, with or without the manifest),
    // each picked as listed and reversed, on both channels, from 3 versions.
    let all = versions();
    let mut seed: u64 = 0xfeed_face_0bad_c0de;
    let mut below = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n.max(1) as u64) as usize
    };
    for case in 0..3_000 {
        let list: Vec<(String, bool, bool, bool)> = (0..below(9)).map(|_| {
            let v = all[below(all.len())].clone();
            let pre = v.contains('-') || below(5) == 0;
            (v, below(6) == 0, pre, below(6) != 0)
        }).collect();
        let json: Vec<Value> = list.iter().map(|(v, d, p, a)| listed(v, *d, *p, *a)).collect();
        let reversed: Vec<Value> = json.iter().rev().cloned().collect();
        for channel in [Channel::Stable, Channel::Beta] {
            for running in ["0.1.0", "0.1.1-beta.2", "0.0.1"] {
                let picked = pick_in(&json, channel, running).map(|c| c.version);
                let other = pick_in(&reversed, channel, running).map(|c| c.version);
                let eligible: Vec<&String> = list.iter().filter(|(v, d, p, a)| !d && *a && channel.takes(v, *p) && crate::update::newer(v, running)).map(|(v, ..)| v).collect();
                match &picked {
                    None => assert!(eligible.is_empty(), "case {case}: {eligible:?} missed"),
                    Some(p) => {
                        assert!(eligible.contains(&p), "case {case}: {p} not eligible");
                        assert!(eligible.iter().all(|e| !crate::update::newer(e, p)), "case {case}: something newer than {p} in {eligible:?}");
                        let o = other.as_ref().expect("the same list reversed picks too");
                        assert!(!crate::update::newer(o, p) && !crate::update::newer(p, o), "case {case}: {p} vs {o}");
                    }
                }
            }
        }
    }
}
