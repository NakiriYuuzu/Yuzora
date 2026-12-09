//! The sidecar's token check, a file of its own so the Kani proof in
//! app/scripts/yuzora/proofs can take it in.

/// Constant-time comparison for the token.
pub(crate) fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
