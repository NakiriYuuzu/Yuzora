//! Properties for 5f278c25: a local folder's plan brings a linked file but
//! never goes through a linked folder.

use super::*;
use proptest::prelude::*;

#[derive(Clone, Copy, Debug)]
enum Kind {
    File,
    FileLink,
    /// A link to a folder outside the one sent.
    OutLink,
    /// A link to another folder inside it (one with no links in it).
    SideLink,
}

fn kind() -> impl Strategy<Value = Kind> {
    prop::sample::select(vec![Kind::File, Kind::FileLink, Kind::OutLink, Kind::SideLink])
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

    #[cfg(unix)]
    #[test]
    fn a_local_plan_never_goes_through_a_linked_folder(folders in 0usize..4, entries in prop::collection::vec((0usize..4, kind()), 0..10)) {
        let root = std::env::temp_dir().join(format!("yuzora-ssh-prop-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (src, out) = (root.join("src"), root.join("outside"));
        std::fs::create_dir_all(out.join("tree/deep")).unwrap();
        std::fs::write(out.join("tree/deep/secret"), "s").unwrap();
        std::fs::write(out.join("file"), "f").unwrap();
        let dirs: Vec<std::path::PathBuf> = std::iter::once(src.clone()).chain((0..folders).map(|i| src.join(format!("d{i}")))).collect();
        for d in &dirs {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::create_dir_all(src.join("shared")).unwrap();
        std::fs::write(src.join("shared/inner"), "i").unwrap();
        let mut files = 1;
        for (i, (at, kind)) in entries.iter().enumerate() {
            let place = dirs[at % dirs.len()].join(format!("e{i}"));
            match kind {
                Kind::File => std::fs::write(&place, "x").unwrap(),
                Kind::FileLink => std::os::unix::fs::symlink(out.join("file"), &place).unwrap(),
                Kind::OutLink => std::os::unix::fs::symlink(out.join("tree"), &place).unwrap(),
                Kind::SideLink => std::os::unix::fs::symlink(src.join("shared"), &place).unwrap(),
            }
            files += usize::from(matches!(kind, Kind::File | Kind::FileLink));
        }
        let plan = local_plan(&src, "/r".into()).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        prop_assert_eq!(plan.dirs.len(), dirs.len() + 1, "{:?}", plan.dirs);
        prop_assert_eq!(plan.files.len(), files, "{:?}", plan.files.iter().map(|f| &f.to).collect::<Vec<_>>());
    }
}
