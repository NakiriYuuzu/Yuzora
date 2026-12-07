//! Feedback never leaves Yuzora's issues page (docs/beta2/research/invariants-security.md).

use super::*;

#[test]
fn feedback_goes_to_yuzoras_issues_whatever_it_says() {
    // Bound: 3,000 seeded random messages of up to 40 characters from 24
    // (URL delimiters, `%`, spaces and new lines, letters, non-ASCII).
    let chars = ['a', 'Z', '0', ' ', '\n', '#', '?', '&', '=', '/', ':', '@', '%', '+', '.', '-', '~', '"', '<', '\\', '\u{e9}', '\u{4e2d}', '\u{1f600}', '\t'];
    let mut seed: u64 = 0xc0ff_ee15_600d_f00d;
    let mut below = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for case in 0..3_000 {
        let message: String = (0..below(41)).map(|_| chars[below(chars.len())]).collect();
        let url = issue_url(Some(message.as_str()));
        let query = url.strip_prefix(&format!("{ISSUES_URL}?body=")).unwrap_or_else(|| panic!("case {case}: {url}"));
        assert!(query.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~%".contains(&b)), "case {case}: {query}");
        let mut decoded = Vec::new();
        let b = query.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' {
                decoded.push(u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap(), 16).unwrap());
                i += 3;
            } else {
                decoded.push(b[i]);
                i += 1;
            }
        }
        let body = message.trim();
        let text = String::from_utf8(decoded).unwrap();
        assert!(text.starts_with(body) && text.contains("Yuzora "), "case {case}: {text:?}");
    }
}
