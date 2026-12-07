//! Properties for the fixes to `plain_str` (see each test's note).

use super::*;
use proptest::prelude::*;

/// A name the usual form reads as itself: letters (some of them Chinese), no device name, no `.` or space at its end.
fn plain_name() -> impl Strategy<Value = String> {
    "[a-z文字][a-z0-9文字_-]{4,11}"
}

/// A name the usual form reads as another: a device name (any case, an extension, spaces before it), or one ending
/// in `.` or a space.
fn odd_name() -> impl Strategy<Value = String> {
    let device = prop_oneof![
        proptest::sample::select(vec!["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]).prop_map(str::to_owned),
        (proptest::sample::select(vec!["COM", "LPT"]), proptest::sample::select(vec!['0', '1', '5', '9', '¹', '²', '³']))
            .prop_map(|(s, d)| format!("{s}{d}")),
    ];
    prop_oneof![
        (device, any::<bool>(), "( {0,2})", prop_oneof![Just(String::new()), "\\.[a-z]{1,3}"])
            .prop_map(|(d, lower, sp, ext)| format!("{}{sp}{ext}", if lower { d.to_lowercase() } else { d })),
        (plain_name(), proptest::sample::select(vec![".", " ", ". ", ".."])).prop_map(|(n, end)| format!("{n}{end}")),
    ]
}

proptest! {
    // ff4e71fc: the usual form is too long at MAX_PATH UTF-16 units, as Windows counts, not UTF-8 bytes: a deep
    // Chinese path under 260 units lost nothing, and one at 260 or more keeps its `\\?\\`.
    #[test]
    fn the_prefix_goes_exactly_when_the_usual_form_fits(names in proptest::collection::vec(plain_name(), 1..40), unc in any::<bool>()) {
        let rest = names.join("\\");
        let (path, plain) = if unc { (format!(r"\\?\UNC\{rest}"), format!(r"\\{rest}")) } else { (format!(r"\\?\C:\{rest}"), format!(r"C:\{rest}")) };
        let fits = plain.encode_utf16().count() < 260;
        prop_assert_eq!(plain_str(&path), if fits { plain } else { path.clone() }, "{} UTF-16 units", path.encode_utf16().count() - 4);
    }

    // dc629243, ff4e71fc: a name the usual form would read as another (a device name, superscript digits too, or a
    // trailing `.` or space) keeps the prefix, wherever it is in the path.
    #[test]
    fn a_name_read_as_another_keeps_the_prefix(before in proptest::collection::vec(plain_name(), 0..4), odd in odd_name(), after in proptest::collection::vec(plain_name(), 0..4)) {
        let names: Vec<String> = before.into_iter().chain([odd]).chain(after).collect();
        let path = format!(r"\\?\C:\{}", names.join("\\"));
        prop_assert_eq!(plain_str(&path), path);
    }
}
