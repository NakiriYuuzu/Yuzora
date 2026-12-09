//! How a path is written, without anything else of host: chat.rs uses these, and Kani's
//! proofs (scripts/yuzora/proofs) bring chat.rs in with only this file as its `host`.

/// Whether a path is written the Windows way: a drive ("C:…") or a UNC or `\\?\` path.
pub fn windows_path(s: &str) -> bool {
    s.as_bytes().get(1) == Some(&b':') || s.starts_with(r"\\")
}

/// A Windows path without the `\\?\` that canonicalize puts in front of it.
pub fn plain(p: &str) -> String {
    if let Some(rest) = p.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        p.strip_prefix(r"\\?\").unwrap_or(p).to_string()
    }
}
