//! Properties for the fix to reading a machine's list of repositories (see the test's note).

use super::*;
use proptest::prelude::*;

proptest! {
    // 4d30d2e3: a repository whose path isn't UTF-8 is passed over, and the rest of the answer is still read;
    // an answer cut short of its end is none.
    #[test]
    fn a_name_that_isnt_utf8_is_passed_over(repos in proptest::collection::vec(("[a-z]{1,6}", any::<bool>()), 0..8), cut in any::<proptest::sample::Index>()) {
        let mut out = b"base\0/b\0".to_vec();
        for (name, utf8) in &repos {
            out.extend_from_slice(b"repo\0/b/");
            out.extend_from_slice(name.as_bytes());
            if !utf8 {
                out.push(0xff);
            }
            out.push(0);
        }
        out.extend_from_slice(b"end\0\0");
        let mut want: Vec<String> = Vec::new();
        for (name, _) in repos.iter().filter(|(_, utf8)| *utf8) {
            if !want.contains(name) {
                want.push(name.clone());
            }
        }
        prop_assert_eq!(listing(&out).map(|l| l.repos.into_iter().map(|r| r.rel).collect::<Vec<_>>()), Some(want));
        // Cut before its last NUL (which ends an empty field, there or not).
        prop_assert!(listing(&out[..cut.index(out.len() - 1)]).is_none());
    }
}
