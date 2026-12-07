//! Properties of the paths a machine without `sh` is given (53844ed0), over
//! generated Windows paths.

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// Windows reads a part of dots and spaces only as `.` or `..`.
fn dots_only(part: &str) -> bool {
    part.chars().all(|c| c == '.' || c == ' ')
}

/// A name Windows opens as a device in any folder, whatever its extension.
fn names_a_device(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).trim_end_matches(' ');
    let upper = stem.to_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|p| {
        upper.strip_prefix(p).is_some_and(|n| {
            ["1", "2", "3", "4", "5", "6", "7", "8", "9", "\u{b9}", "\u{b2}", "\u{b3}"].contains(&n)
        })
    });
    numbered || ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&upper.as_str())
}

/// A part a Windows machine reads as the name it is.
fn plain_part() -> impl Strategy<Value = String> {
    prop_oneof![
        "[A-Za-z0-9_][A-Za-z0-9 _()'.-]{0,7}",
        // Close to a device name, or to dots.
        "(con|nul|aux|prn|com|lpt)[0-9a-z .]{0,3}",
        "[. ]{0,2}[a-z][. ]{0,2}",
    ]
    .prop_filter("a plain name", |p| {
        !dots_only(p) && !p.contains(':') && !names_a_device(p)
    })
}

/// What Windows would take for something else than a name in a folder.
fn hostile_part() -> impl Strategy<Value = String> {
    prop_oneof![
        "[. ]{1,4}".prop_filter("not empty", |p| !p.is_empty()),
        "(CON|con|Nul|AUX|prn|CONIN\\$|conout\\$)( {0,2})(\\.[a-z]{1,3})?",
        "(COM|com|LPT|lpt)[1-9\u{b9}\u{b2}\u{b3}]( ?)(\\.[a-z]{0,3})?",
        "[a-z]{1,4}:[a-z]{0,4}",
    ]
}

fn separator() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["\\", "/", "\\\\", "//", "/\\"])
}

/// A root, as written and as a Windows machine is given it.
fn root() -> impl Strategy<Value = (String, String)> {
    prop_oneof![
        "[A-Za-z]".prop_map(|d| (format!("{d}:"), format!("{d}:"))),
        (
            prop::sample::select(vec!["\\\\", "//", "/\\", "\\/"]),
            plain_part().prop_filter("a server", |s| s != "?"),
            plain_part().prop_filter("a share", |s| {
                let s = s.trim_end_matches([' ', '.']);
                !s.eq_ignore_ascii_case("pipe") && !s.eq_ignore_ascii_case("IPC$")
            }),
            separator(),
        )
            .prop_map(|(lead, server, share, sep)| {
                (format!("{lead}{server}{sep}{share}"), format!("\\\\{server}\\{share}"))
            }),
    ]
}

/// A path of plain parts after a root, with any separators.
fn written(root: &str, parts: &[String], seps: &[&str], trailing: bool) -> String {
    let mut path = root.to_owned();
    for (i, part) in parts.iter().enumerate() {
        path.push_str(seps[i % seps.len()]);
        path.push_str(part);
    }
    if trailing || parts.is_empty() {
        path.push('\\');
    }
    path
}

proptest! {
    #![proptest_config(config(512))]

    /// A path of plain names is given with one backslash between its parts,
    /// and what is given is given again unchanged.
    #[test]
    fn a_path_of_plain_names_is_given_with_one_backslash_between_its_parts(
        (root, given_root) in root(),
        parts in prop::collection::vec(plain_part(), 0..5),
        seps in prop::collection::vec(separator(), 1..4),
        trailing in any::<bool>(),
    ) {
        let path = written(&root, &parts, &seps, trailing);
        let mut want = given_root.clone();
        for part in &parts {
            want.push('\\');
            want.push_str(part);
        }
        if want.ends_with(':') {
            want.push('\\');
        }
        let given = windows_path(&path);
        prop_assert_eq!(given.as_deref(), Ok(want.as_str()), "{}", path);
        let again = windows_path(&want);
        prop_assert_eq!(again.as_deref(), Ok(want.as_str()));
    }

    /// Whatever a path holds, what is given names no device, no stream and no
    /// `.` or `..` in any part, has no slash and one backslash between parts.
    #[test]
    fn what_is_given_has_no_device_stream_or_dot_part(
        (root, _) in root(),
        parts in prop::collection::vec(prop_oneof![plain_part(), hostile_part()], 0..5),
        seps in prop::collection::vec(separator(), 1..4),
    ) {
        let path = written(&root, &parts, &seps, false);
        if let Ok(given) = windows_path(&path) {
            prop_assert!(!given.contains('/'), "{}", given);
            let (head, rest) = match given.strip_prefix("\\\\") {
                Some(unc) => ("", unc),
                None => (&given[..2], &given[3..]),
            };
            prop_assert!(head.is_empty() || head.ends_with(':'));
            for part in rest.split('\\').filter(|p| !p.is_empty()).skip(usize::from(head.is_empty())) {
                prop_assert!(!dots_only(part) && !part.contains(':') && !names_a_device(part), "{} from {}", given, path);
            }
            prop_assert!(!rest.contains("\\\\"), "{}", given);
        }
    }

    /// One part Windows reads as something else, anywhere in the path, and
    /// the path is refused before anything is sent.
    #[test]
    fn a_path_with_a_device_stream_or_dot_part_anywhere_is_refused(
        (root, _) in root(),
        mut parts in prop::collection::vec(plain_part(), 0..4),
        hostile in hostile_part(),
        at in any::<prop::sample::Index>(),
        seps in prop::collection::vec(separator(), 1..4),
    ) {
        let at = at.index(parts.len() + 1);
        parts.insert(at, hostile);
        let path = written(&root, &parts, &seps, false);
        prop_assert!(windows_path(&path).is_err(), "{} was given as {:?}", path, windows_path(&path));
    }
}
