//! Properties for 99c7f71d (a link goes to the trash as itself) and 1d56fb2d
//! (a move across filesystems copies the file or link, then removes it).

use super::*;
use proptest::prelude::*;

fn scratch(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("yuzora-trash-prop-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, failure_persistence: None, ..ProptestConfig::default() })]

    #[cfg(unix)]
    #[test]
    fn a_link_goes_to_the_trash_as_itself_never_the_file_it_names(name in "[a-zA-Z0-9 _%-]{1,10}", text in "[a-z]{0,20}") {
        let d = scratch("link");
        let (real, link) = (d.join("real.md"), d.join(format!("t/{name}.md")));
        std::fs::create_dir_all(d.join("t")).unwrap();
        std::fs::write(&real, &text).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let at = absolute(&link).unwrap();
        let own = std::fs::canonicalize(d.join("t")).unwrap().join(format!("{name}.md"));
        let moved = freedesktop(&at, &d.join("Trash"));
        let trashed = std::fs::symlink_metadata(d.join(format!("Trash/files/{name}.md"))).map(|m| m.file_type().is_symlink()).ok();
        let left = std::fs::read_to_string(&real).ok();
        let _ = std::fs::remove_dir_all(&d);
        prop_assert_eq!(at, own);
        prop_assert!(moved.is_ok());
        prop_assert_eq!((trashed, left), (Some(true), Some(text)));
    }

    #[cfg(unix)]
    #[test]
    fn a_move_across_filesystems_keeps_the_bytes_or_the_link(bytes in prop::collection::vec(any::<u8>(), 0..2048), link in any::<bool>()) {
        let d = scratch("copy");
        let (from, to) = (d.join("a.md"), d.join("to/a.md"));
        std::fs::create_dir_all(d.join("to")).unwrap();
        std::fs::write(d.join("target"), &bytes).unwrap();
        if link {
            std::os::unix::fs::symlink(d.join("target"), &from).unwrap();
        } else {
            std::fs::write(&from, &bytes).unwrap();
        }
        let moved = copy_then_remove(&from, &to);
        let gone = std::fs::symlink_metadata(&from).is_err();
        let (is_link, now) = (std::fs::symlink_metadata(&to).map(|m| m.file_type().is_symlink()).ok(), std::fs::read(&to).ok());
        let _ = std::fs::remove_dir_all(&d);
        prop_assert!(moved.is_ok() && gone);
        prop_assert_eq!((is_link, now), (Some(link), Some(bytes)));
    }
}
