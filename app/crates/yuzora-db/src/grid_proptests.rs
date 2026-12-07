//! Properties of what the cell editor's text makes of a cell.

use proptest::prelude::*;

use super::*;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 512, failure_persistence: None, ..ProptestConfig::default() }
}

/// Text of one-unit and two-unit (UTF-16) characters, as an input method writes it.
fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(prop_oneof![Just('a'), Just('中'), Just('ㄓ'), Just('𠀀'), Just('é'), Just(' ')], 0..6)
        .prop_map(|c| c.into_iter().collect())
}

fn utf16(s: &str) -> usize {
    s.encode_utf16().count()
}

proptest! {
    #![proptest_config(config())]

    /// f9a2b403: what an input method is still composing is never part of the cell, wherever it
    /// stands; what was chosen around it stays.
    #[test]
    fn a_composition_is_never_part_of_the_cell(chosen in text(), composing in text(), after in text()) {
        let whole = format!("{chosen}{composing}{after}");
        let from = utf16(&chosen);
        prop_assert_eq!(without_marked(&whole, Some(from..from + utf16(&composing))), format!("{chosen}{after}"));
        prop_assert_eq!(without_marked(&whole, None), whole.clone());
    }
}
