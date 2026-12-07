//! Properties for the fix to the status bar's one-script answer (see the test's note).

use super::*;
use proptest::prelude::*;

/// A whole answer of [`REMOTE_SCRIPT`] on a branch, and the branch.
fn whole() -> impl Strategy<Value = (String, String)> {
    ("[a-z][a-z0-9/._-]{0,12}", "[01]", prop_oneof![Just(String::new()), "[a-z]{1,6}/[a-z]{1,6}\0(ahead [0-9]{1,2}|behind [0-9]{1,2}|)\n"], 0i32..3).prop_map(|(branch, promisor, body, fe)| {
        (format!("rc=0\nhead=refs/heads/{branch}\npromisor={promisor}\n{body}\nfe={fe}\n"), branch)
    })
}

proptest! {
    // 7e487e37: only a whole answer is one. Cut anywhere, it says nothing (the steps ask instead) rather than a
    // branch with no upstream; and only git's own exit codes (0, 1 detached, 128 not a repo) answer.
    #[test]
    fn half_an_answer_is_never_an_answer((text, branch) in whole(), cut in any::<proptest::sample::Index>(), rc in 2i32..300) {
        let out = |t: &str| ExecOutput { code: 0, stdout: t.as_bytes().to_vec(), stderr: Vec::new() };
        prop_assert_eq!(parse_script(&out(&text)).flatten().and_then(|s| s.branch), Some(branch));
        let at = cut.index(text.len());
        prop_assert_eq!(parse_script(&out(&text[..at])), None, "cut at {}: {:?}", at, &text[..at]);
        if rc != 128 {
            prop_assert_eq!(parse_script(&out(&format!("rc={rc}\n"))), None);
        }
    }
}
