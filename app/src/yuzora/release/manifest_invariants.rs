//! Invariants of the update manifest (docs/beta2/research/invariants-security.md).

use super::*;

const MANIFEST_FIXTURE: &[u8] = include_bytes!("fixtures/yuzora-update.json");
const SIGNATURE_FIXTURE: &[u8] = include_bytes!("fixtures/yuzora-update.json.sig");
const TEST_KEY: &str = include_str!("fixtures/test-key.pub");
const DOWNLOADS: &str = "https://github.com/NakiriYuuzu/Yuzora/releases/download";

#[test]
fn no_changed_manifest_verifies() {
    // Bound: 5,000 seeded random changes of the signed manifest (1 to 3
    // bytes set, inserted or removed, or its end cut), each against the
    // signature of the original.
    let keys = vec![TEST_KEY.trim().to_owned()];
    assert!(verify(MANIFEST_FIXTURE, SIGNATURE_FIXTURE, &keys).is_ok());
    let mut seed: u64 = 0x0bad_5eed_1234_5678;
    let mut below = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n.max(1) as u64) as usize
    };
    for case in 0..5_000 {
        let mut bytes = MANIFEST_FIXTURE.to_vec();
        for _ in 0..1 + below(3) {
            match below(4) {
                0 if !bytes.is_empty() => {
                    let at = below(bytes.len());
                    bytes[at] = below(256) as u8;
                }
                1 => bytes.insert(below(bytes.len() + 1), below(256) as u8),
                2 if !bytes.is_empty() => drop(bytes.remove(below(bytes.len()))),
                _ => bytes.truncate(below(bytes.len() + 1)),
            }
        }
        if bytes != MANIFEST_FIXTURE {
            assert!(read(&bytes, SIGNATURE_FIXTURE, &keys, "0.1.0-beta.3", DOWNLOADS).is_err(), "case {case}");
        }
    }
}

#[test]
fn every_file_a_manifest_names_is_in_its_own_release() {
    // A URL's path as curl sends it (RFC 3986 dot segments removed) stays
    // under `<downloads>/v<version>/`. Bound: every name of at most 3
    // characters of {., a, -, _, /, %} (259), as each kind of file.
    fn without_dots(path: &str) -> String {
        let mut out: Vec<&str> = Vec::new();
        let parts: Vec<&str> = path.split('/').collect();
        for (i, part) in parts.iter().enumerate() {
            let last = i == parts.len() - 1;
            match *part {
                "." => {
                    if last {
                        out.push("");
                    }
                }
                ".." => {
                    out.pop();
                    if last {
                        out.push("");
                    }
                }
                p => out.push(p),
            }
        }
        out.join("/")
    }
    let good: serde_json::Value = serde_json::from_slice(MANIFEST_FIXTURE).unwrap();
    let prefix = format!("{DOWNLOADS}/v0.1.0-beta.3/");
    let mut names = vec![String::new()];
    let mut last = names.clone();
    for _ in 0..3 {
        last = last.iter().flat_map(|n| [".", "a", "-", "_", "/", "%"].map(|c| format!("{n}{c}"))).collect();
        names.extend(last.iter().cloned());
    }
    assert_eq!(names.len(), 259);
    let mut escaped = Vec::new();
    for name in &names {
        for field in ["target", "notes", "localized"] {
            let mut m = good.clone();
            let url = format!("{prefix}{name}");
            match field {
                "target" => m["targets"]["macos-aarch64"]["url"] = url.clone().into(),
                "notes" => m["notes"]["url"] = url.clone().into(),
                _ => m["localized_notes"] = serde_json::json!({ "zh-TW": { "url": url, "sha256": "5".repeat(64) } }),
            }
            let m: Manifest = serde_json::from_value(m).unwrap();
            if checks(&m, "0.1.0-beta.3", DOWNLOADS).is_ok() {
                let path = format!("/NakiriYuuzu/Yuzora/releases/download/v0.1.0-beta.3/{name}");
                let sent = without_dots(&path);
                if !sent.starts_with("/NakiriYuuzu/Yuzora/releases/download/v0.1.0-beta.3/") || sent.ends_with('/') {
                    escaped.push(format!("{field} {name:?} -> {sent}"));
                }
            }
        }
    }
    assert!(escaped.is_empty(), "{escaped:#?}");
}
