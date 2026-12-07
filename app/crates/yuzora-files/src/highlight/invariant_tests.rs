//! Invariants of the highlighter (docs/beta2/research/invariants-models.md,
//! "files"): language detection ignores folders and case, and every span
//! the highlighter gives is in order, inside the text and on character
//! boundaries, for every language and any text.

use super::*;
use proptest::prelude::*;

/// Bounded proof over the whole language table (every language's names x
/// 4 spellings x 3 folders): a name finds its language whatever its case
/// and whatever folder holds it, with / or \ between them.
#[test]
fn detection_ignores_case_and_folders_over_the_whole_table() {
    let mut cases = 0;
    for lang in Lang::all() {
        for name in lang.names() {
            let file = match name.strip_suffix('*') {
                Some(start) => format!("{start}local"),
                None if name.contains('.') || Lang::detect(name) == Some(*lang) => name.to_owned(),
                // An id or alias: as a file's extension.
                None => format!("x.{name}"),
            };
            let want = Lang::detect(&file);
            assert_eq!(want, Some(*lang), "{file:?} for {}", lang.id());
            let title: String = file.chars().enumerate().map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c }).collect();
            for spelling in [file.clone(), file.to_ascii_uppercase(), title, file.to_ascii_lowercase()] {
                for dir in ["", "src/a.b/", "C:\\work\\"] {
                    assert_eq!(Lang::detect(&format!("{dir}{spelling}")), want, "{dir}{spelling}");
                    cases += 1;
                }
            }
        }
    }
    assert!(cases > 1000, "{cases}");
    println!("{cases} paths");
}

/// Text that parsers find hard: code-ish ASCII, multibyte characters,
/// unfinished strings and comments, odd line ends.
fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            "[a-z0-9_ ]{1,6}",
            Just("\"".to_owned()),
            Just("'".to_owned()),
            Just("/*".to_owned()),
            Just("<!--".to_owned()),
            Just("#".to_owned()),
            Just("{".to_owned()),
            Just("}".to_owned()),
            Just("(".to_owned()),
            Just("\n".to_owned()),
            Just("\r\n".to_owned()),
            Just("\t".to_owned()),
            Just("é".to_owned()),
            Just("世界".to_owned()),
            Just("🦀".to_owned()),
            Just("fn".to_owned()),
            Just("let".to_owned()),
            Just("<a>".to_owned()),
            Just("---".to_owned()),
        ],
        0..24,
    )
    .prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    /// Every language, any text: spans in order, not overlapping, inside
    /// the text, on character boundaries; and the runs behind them cover
    /// the text with no gap.
    #[test]
    fn spans_are_ordered_and_on_char_boundaries(pick in any::<prop::sample::Index>(), text in text()) {
        let lang = *pick.get(Lang::all());
        let mut end = 0;
        for (range, _) in highlight(lang, &text) {
            prop_assert!(range.start >= end && range.start < range.end && range.end <= text.len(), "{range:?} in {text:?} ({})", lang.id());
            prop_assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end), "{range:?} in {text:?} ({})", lang.id());
            end = range.end;
        }
        if !text.is_empty() {
            let mut parser = Parser::new();
            parser.set_language(&lang.ts_language()).unwrap();
            let tree = parser.parse(&text, None).unwrap();
            let mut at = 0;
            for (range, _) in runs_for(lang, &tree, &text, 0..text.len()) {
                prop_assert_eq!(range.start, at, "a gap or overlap in {:?} ({})", text, lang.id());
                prop_assert!(range.end > range.start && text.is_char_boundary(range.end));
                at = range.end;
            }
            prop_assert_eq!(at, text.len());
        }
    }
}
