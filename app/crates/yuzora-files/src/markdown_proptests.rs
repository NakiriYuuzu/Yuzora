//! Properties of the Markdown preview's image paths: what the fixes to them
//! restored, over generated URLs.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// Two characters that start a network path on Windows, each spelled as a
/// slash, a backslash or a percent escape of one.
fn separator() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["/", "\\", "%2F", "%2f", "%5C", "%5c"])
}

proptest! {
    #![proptest_config(config(512))]

    /// 18e6937f: a `%` before a multibyte character is no escape, and decoding
    /// it never slices into the character.
    #[test]
    fn a_stray_percent_before_any_character_is_kept_as_it_is(
        before in "[a-z]{0,5}",
        c in any::<char>().prop_filter("not ASCII", |c| !c.is_ascii()),
        after in "[a-z0-9]{0,5}",
    ) {
        let base = Path::new("/repo/docs");
        let name = format!("{before}%{c}{after}.png");
        prop_assert_eq!(image_path(&name, Some(base)), Some(base.join(&name)));
    }

    /// 18e6937f: whatever the URL, finding its path never panics.
    #[test]
    fn any_image_url_is_read_without_a_panic(url in "\\PC{0,24}") {
        let _ = image_path(&url, Some(Path::new("/repo/docs")));
    }

    /// 6aeb897e: a path that starts with two separators, in any mix of slashes
    /// and escapes, as a plain path or a file URI, is a network path and is not
    /// loaded.
    #[test]
    fn a_network_path_is_refused_whichever_slashes_and_escapes_spell_it(
        uri in any::<bool>(),
        first in separator(),
        second in separator(),
        host in "[a-z][a-z0-9]{0,6}",
        share in "[a-z]{1,6}",
    ) {
        let url = format!(
            "{}{first}{second}{host}/{share}/a.png",
            if uri { "file://" } else { "" }
        );
        prop_assert_eq!(image_path(&url, Some(Path::new("/repo/docs"))), None, "{}", url);
    }

    /// 78d1debd: a file URI's `/C:/…` names the drive on Windows and only
    /// there; anything else is left as it is.
    #[test]
    fn a_drive_in_a_file_uri_loses_its_slash_on_windows_only(
        letter in "[A-Za-z]",
        rest in prop::option::of(("[/\\\\]", "[a-z/]{0,8}")),
        other in "/[a-z0-9:/]{0,8}",
    ) {
        let rest = rest.map(|(sep, tail)| format!("{sep}{tail}")).unwrap_or_default();
        let path = format!("/{letter}:{rest}");
        prop_assert_eq!(drive_of_uri(&path, true), &path[1..]);
        prop_assert_eq!(drive_of_uri(&path, false), path.as_str());
        let drive_shaped = other.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic)
            && other.as_bytes().get(2) == Some(&b':')
            && other.as_bytes().get(3).is_none_or(|&c| c == b'/' || c == b'\\');
        if !drive_shaped {
            prop_assert_eq!(drive_of_uri(&other, true), other.as_str());
        }
    }
}

proptest! {
    #![proptest_config(config(128))]

    /// 5df6bb0c (S3): with one worker, every bitmap is read before any SVG,
    /// each kind in the order it was asked for.
    #[test]
    fn with_one_worker_every_bitmap_is_read_before_any_svg(
        wanted in prop::collection::vec(
            ("[a-z]{1,4}", prop::sample::select(vec!["png", "svg", "SVG", "jpg", "gif", "txt"])),
            0..12,
        ),
    ) {
        let wanted: Vec<PathBuf> = wanted
            .iter()
            .enumerate()
            .map(|(i, (stem, ext))| PathBuf::from(format!("/r/{stem}{i}.{ext}")))
            .collect();
        let read = Mutex::new(Vec::new());
        read_images(
            wanted.iter().map(|p| (p.clone(), None)).collect(),
            &crate::svg::Cancel::default(),
            1,
            |path: &Path, _, _: &crate::svg::Cancel| {
                read.lock().unwrap().push(path.to_path_buf());
                Found::Nothing
            },
            |_, _| {},
        );
        let (mut want, svgs): (Vec<PathBuf>, Vec<PathBuf>) =
            wanted.into_iter().partition(|p| !is_svg(p));
        want.extend(svgs);
        prop_assert_eq!(read.into_inner().unwrap(), want);
    }
}
