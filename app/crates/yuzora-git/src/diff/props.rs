//! Properties for the fixes to the line and word diffs (see each test's note).

use super::*;
use proptest::prelude::*;

/// Whether `cs` turns `a` into `b`: in order, apart, and what lies between them the same on both sides.
fn is_edit_script(a: &[u32], b: &[u32], cs: &[Change]) -> Result<(), String> {
    let (mut pa, mut pb) = (0, 0);
    for c in cs {
        if c.a.start < pa || c.b.start < pb || c.a.end > a.len() || c.b.end > b.len() || c.a.start > c.a.end || c.b.start > c.b.end {
            return Err(format!("{c:?} out of order or bounds"));
        }
        if c.a.start - pa != c.b.start - pb || a[pa..c.a.start] != b[pb..c.b.start] {
            return Err(format!("what is kept before {c:?} differs"));
        }
        (pa, pb) = (c.a.end, c.b.end);
    }
    if a[pa..] != b[pb..] {
        return Err("what is kept at the end differs".into());
    }
    Ok(())
}

/// Lines where each anchor leaves the next one in the gap before it (as `a_chain_of_anchors…`), with some lines
/// changed here and there.
fn chain() -> impl Strategy<Value = (Vec<u32>, Vec<u32>)> {
    (300u32..3000, proptest::collection::vec(any::<proptest::sample::Index>(), 0..4)).prop_map(|(n, touched)| {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for i in (1..=n).rev() {
            a.extend([i, i + 1]);
            b.extend([i, 1_000_000 + i]);
        }
        for t in touched {
            let i = t.index(b.len());
            b[i] = 2_000_000 + i as u32;
        }
        (a, b)
    })
}

/// Text from words, spaces, tabs and line feeds.
fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(prop_oneof!["[a-c]{1,3}", Just(" ".to_owned()), Just("  ".to_owned()), Just("\t".to_owned()), Just("\n".to_owned()), Just("(".to_owned())], 0..12).prop_map(|t| t.concat())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    // 6e9e647f: Patience is an edit script for any two texts, and runs on a small stack whatever the anchors: one
    // call per level overflowed a worker thread's stack and aborted the app.
    #[test]
    fn patience_is_an_edit_script_on_a_small_stack(pair in prop_oneof![
        (proptest::collection::vec(0u32..6, 0..60), proptest::collection::vec(0u32..6, 0..60)),
        chain(),
    ]) {
        let (a, b) = pair;
        let (a2, b2) = (a.clone(), b.clone());
        let cs = std::thread::Builder::new().stack_size(256 << 10).spawn(move || patience(&a2, &b2)).unwrap().join().unwrap();
        prop_assert_eq!(is_edit_script(&a, &b, &cs), Ok(()));
    }
}

/// The marked text of `s`.
fn marked<'a>(s: &'a str, ranges: &[Range<usize>]) -> Vec<&'a str> {
    ranges.iter().map(|r| &s[r.clone()]).collect()
}

proptest! {
    // 97820769: under Ignore no whitespace is marked, so no mark begins or ends with any.
    #[test]
    fn under_ignore_no_mark_begins_or_ends_with_whitespace(a in text(), b in text()) {
        let (l, r) = diff_words(&a, &b, Whitespace::Ignore);
        for m in marked(&a, &l).into_iter().chain(marked(&b, &r)) {
            prop_assert!(!m.starts_with(char::is_whitespace) && !m.ends_with(char::is_whitespace), "{:?} in {:?} / {:?}", m, a, b);
        }
    }

    // 97820769: under Trim whitespace inside a line counts, so a line that differs only there has it marked on both
    // sides; whitespace that begins or ends it doesn't, so a change there alone marks nothing.
    #[test]
    fn under_trim_whitespace_inside_a_line_is_marked_and_at_its_ends_is_not(words in proptest::collection::vec("[a-c]{1,3}", 2..6), gap in any::<proptest::sample::Index>(), wider in proptest::sample::select(vec!["  ", "\t", " \t"]), ends in ("[ \t]{0,2}", "[ \t]{0,2}")) {
        let a = words.join(" ");
        let at = gap.index(words.len() - 1);
        let b = words[..=at].join(" ") + wider + &words[at + 1..].join(" ");
        let (l, r) = diff_words(&a, &b, Whitespace::Trim);
        prop_assert!(!l.is_empty() && !r.is_empty(), "{:?} / {:?}", a, b);
        let padded = format!("{}{a}{}", ends.0, ends.1);
        prop_assert_eq!(diff_words(&a, &padded, Whitespace::Trim), (vec![], vec![]), "{:?} / {:?}", a, padded);
    }

    // 97820769: under Exact all whitespace counts: two texts that differ have something marked.
    #[test]
    fn under_exact_texts_that_differ_have_marks(a in text(), b in text()) {
        let (l, r) = diff_words(&a, &b, Whitespace::Exact);
        prop_assert_eq!(l.is_empty() && r.is_empty(), a == b, "{:?} / {:?}", a, b);
    }
}
