//! Properties for 599b34e1: Notepad opens only a copy an edit made, whatever
//! path a script names.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn notepad_opens_nothing_but_a_copy_an_edit_made(path in any::<String>()) {
        let err = host_module().call("openInNotepad", &HostArguments::new([HostValue::Str(path)])).unwrap_err();
        prop_assert!(err.to_string().contains("not-an-edit-copy"), "{}", err);
    }
}
