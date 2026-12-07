//! Properties for the fix to how the status cache tells a gitlink (see the test's note).

use super::*;
use proptest::prelude::*;

proptest! {
    // bf9705df: a mode as `ls-files -s` prints it is a gitlink's by its type bits, as git tells one
    // (`S_ISGITLINK`), whatever the other bits are: `160755` and `360000` from an index made by hand too.
    #[test]
    fn a_gitlink_is_told_by_its_type_bits(mode in prop_oneof![0u32..0o1000000, 0o160000u32..0o170000, (0u32..8).prop_map(|hi| (hi << 15) | 0o160000)]) {
        prop_assert_eq!(is_gitlink(&format!("{mode:06o}")), mode & 0o170000 == 0o160000, "{:06o}", mode);
    }
}
