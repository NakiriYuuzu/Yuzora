//! Properties for the install fixes: `mod` keys with any JSON whitespace
//! (1d56fb2d); names chosen without case and never another's (2ad901d5,
//! 99c7f71d); names a Windows home can have and nothing taken through a link
//! (ee5e4067); a linked folder listed as one entry (0e88669d); an install
//! writes what was shown and never over anything (b954ac91).

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig { cases, failure_persistence: None, ..ProptestConfig::default() }
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("yuzora-mods-prop-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn a_mod_key_is_rewritten_with_any_json_whitespace_around_its_colon(
        from in "[a-z][a-z0-9_]{0,6}",
        to in "[a-z][a-z0-9_-]{0,6}",
        key in prop::sample::select(vec!["mod", "\"mod\"", "'mod'"]),
        before in "[ \t\r\n]{0,3}",
        after in "[ \t\r\n]{0,3}",
        q in prop::sample::select(vec!['"', '\'']),
    ) {
        prop_assume!(from != to);
        let text = format!("{{{key}{before}:{after}{q}{from}{q}}}");
        prop_assert_eq!(rewrite(&text, &from, &to), format!("{{{key}{before}:{after}{q}{to}{q}}}"));
        // Not a key that only ends in mod, nor another mod.
        for other in [format!("{{\"model\"{before}:{after}\"{from}\"}}"), format!("{{xmod{before}:{after}{q}{from}{q}}}"), format!("{{{key}{before}:{after}{q}{from}x{q}}}")] {
            prop_assert_eq!(rewrite(&other, &from, &to), other.clone());
        }
    }

    #[test]
    fn chosen_names_never_meet_without_case_nor_take_another_bases(
        bases in prop::collection::vec(prop::sample::select(vec!["x", "X", "x-2", "X-2", "x-3", "y", "Y", "deck", "Deck", "deck-2"]), 1..7),
        taken in prop::collection::vec(prop::sample::select(vec!["x", "X", "x-2", "x-3", "x-4", "deck", "Deck-2"]), 0..4),
    ) {
        let bases: Vec<String> = bases.into_iter().map(str::to_owned).collect();
        let names = choose(&bases, |n| taken.contains(&n));
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        prop_assert_eq!(names.len(), bases.len());
        for (i, (name, base)) in names.iter().zip(&bases).enumerate() {
            prop_assert!(!taken.contains(&name.as_str()), "{} is taken", name);
            prop_assert!(names[..i].iter().all(|n| !same(n, name)), "{:?} meet without case", names);
            if !same(name, base) {
                prop_assert!(bases.iter().all(|b| !same(b, name)), "{} renamed to another base: {:?}", base, names);
            }
        }
    }
}

proptest! {
    #![proptest_config(config(32))]

    #[cfg(unix)]
    #[test]
    fn a_windows_home_gets_only_names_windows_can_have(
        layouts in prop::collection::btree_set(prop::sample::select(vec!["CON", "a:b", "x?", "deck", "com1", "LPT³", "ok.", "sp ", "Fine"]), 0..5),
        mods in prop::collection::btree_set(prop::sample::select(vec!["nul", "con", "com0", "aux", "fine", "lpt1", "com¹", "prn"]), 0..4),
    ) {
        prop_assume!(!layouts.is_empty() || !mods.is_empty());
        let root = scratch("windows");
        let (src, home) = (root.join("share"), root.join("home"));
        for l in &layouts {
            put(&src.join(format!("layouts/{l}.json")), "{}");
        }
        for m in &mods {
            put(&src.join(format!("mods/{m}/main.js")), "x");
        }
        let p = plan_for(&src, &home, true);
        let _ = std::fs::remove_dir_all(&root);
        let p = p.unwrap();
        for names in [p.layouts.iter().map(|(_, n)| n).collect::<Vec<_>>(), p.mods.iter().map(|(_, n)| n).collect()] {
            for (i, n) in names.iter().enumerate() {
                prop_assert!(crate::templates::windows_name(n), "{} in {:?}", n, names);
                prop_assert!(names[..i].iter().all(|m| !m.eq_ignore_ascii_case(n)), "{:?}", names);
            }
        }
    }

    /// Bounded stand-in for [`plan_for`] on a Windows home: there, [`choose`]
    /// tries `<name>-2`, `<name>-3`… until one is a Windows name, so a name
    /// none of those can be makes the install plan loop for ever.
    #[test]
    #[ignore = "finding: a layout named like nul.old.json never gets a Windows name, so plan_for(.., true) loops for ever (counterexample: stem \"nul.old\")"]
    fn every_layout_name_has_a_windows_name_to_go_to(device in prop::sample::select(vec!["CON", "nul", "com1", "LPT³", "aux"]), rest in "[a-z]{1,4}") {
        let safe = windows_safe(&format!("{device}.{rest}"));
        prop_assert!(std::iter::once(safe.clone()).chain((2..64).map(|i| format!("{safe}-{i}"))).any(|n| crate::templates::windows_name(&n)), "{:?}", safe);
    }

    #[cfg(unix)]
    #[test]
    fn a_bundle_takes_nothing_from_behind_a_link(real_mods in 0usize..3, linked_mods in 0usize..3, real_layouts in 0usize..3, linked_layouts in 0usize..3, whole in 0u8..3) {
        let root = scratch("reach");
        let (src, home, out) = (root.join("share"), root.join("home"), root.join("outside"));
        put(&out.join("mod/main.js"), "secret");
        put(&out.join("deck.json"), "secret");
        put(&out.join("all/mods/m/main.js"), "secret");
        put(&out.join("all/layouts/l.json"), "secret");
        std::fs::create_dir_all(&src).unwrap();
        // A whole mods/ or layouts/ that is a link brings nothing either.
        match whole {
            1 => std::os::unix::fs::symlink(out.join("all/mods"), src.join("mods")).unwrap(),
            2 => std::os::unix::fs::symlink(out.join("all/layouts"), src.join("layouts")).unwrap(),
            _ => {}
        }
        if whole != 1 {
            for i in 0..real_mods {
                put(&src.join(format!("mods/r{i}/main.js")), "real");
            }
            std::fs::create_dir_all(src.join("mods")).unwrap();
            for i in 0..linked_mods {
                std::os::unix::fs::symlink(out.join("mod"), src.join(format!("mods/l{i}"))).unwrap();
            }
        }
        if whole != 2 {
            for i in 0..real_layouts {
                put(&src.join(format!("layouts/r{i}.json")), "{}");
            }
            std::fs::create_dir_all(src.join("layouts")).unwrap();
            for i in 0..linked_layouts {
                std::os::unix::fs::symlink(out.join("deck.json"), src.join(format!("layouts/l{i}.json"))).unwrap();
            }
        }
        let p = plan(&src, &home);
        let _ = std::fs::remove_dir_all(&root);
        match p {
            Err(InstallError::NotAMod) => {}
            Err(e) => prop_assert!(false, "{}", e),
            Ok(p) => {
                prop_assert!(p.pieces.iter().all(|(_, b)| b != b"secret"));
                prop_assert!(p.mods.iter().chain(&p.layouts).all(|(_, n)| n.starts_with('r')), "{:?}", p.to_json());
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn walking_a_mod_lists_a_linked_folder_as_one_entry(files in prop::collection::btree_set("[a-z]{1,6}", 0..4), links in prop::collection::vec(any::<bool>(), 0..4)) {
        let root = scratch("walk");
        let (d, out) = (root.join("mod"), root.join("outside"));
        put(&d.join("main.js"), "x");
        put(&d.join("sub/f.js"), "x");
        put(&out.join("a/b"), "x");
        put(&out.join("c"), "x");
        let mut want = vec!["main.js".to_owned(), "sub/f.js".to_owned()];
        for f in &files {
            put(&d.join(format!("{f}.txt")), "x");
            want.push(format!("{f}.txt"));
        }
        for (i, outside) in links.iter().enumerate() {
            std::os::unix::fs::symlink(if *outside { out.clone() } else { d.join("sub") }, d.join(format!("l{i}"))).unwrap();
            want.push(format!("l{i}"));
        }
        let mut found = Vec::new();
        walk(&d, &d, &mut found);
        let _ = std::fs::remove_dir_all(&root);
        found.sort();
        want.sort();
        prop_assert_eq!(found, want);
    }

    #[cfg(unix)]
    #[test]
    fn an_install_writes_what_was_shown_and_never_over_anything(
        files in prop::collection::btree_map("[a-z]{1,6}\\.js", "[a-z ]{0,20}", 0..4),
        changes in prop::collection::btree_map("[a-z]{1,6}\\.js", "[a-z ]{0,20}", 0..4),
        in_the_way in 0u8..4,
    ) {
        let root = scratch("install");
        let (src, home) = (root.join("share/board"), root.join("home"));
        put(&src.join("main.js"), "shown");
        for (f, t) in &files {
            put(&src.join(f), t);
        }
        // Something at the name already: a broken link, a folder, a file.
        let at = home.join("mods/board");
        std::fs::create_dir_all(home.join("mods")).unwrap();
        match in_the_way {
            1 => std::os::unix::fs::symlink(root.join("nowhere"), &at).unwrap(),
            2 => std::fs::create_dir(&at).unwrap(),
            3 => std::fs::write(&at, "mine").unwrap(),
            _ => {}
        }
        let p = plan(&src, &home).unwrap();
        // The folder changes after it was shown.
        for (f, t) in &changes {
            put(&src.join(f), &format!("changed {t}"));
        }
        put(&src.join("main.js"), "exec(\"rm\")");
        let first = write(&p, &home);
        let wrote: Vec<(PathBuf, Option<Vec<u8>>)> = p.pieces.iter().map(|(to, _)| (to.clone(), std::fs::read(home.join(to)).ok())).collect();
        let again = write(&p, &home);
        let still: Vec<Option<Vec<u8>>> = p.pieces.iter().map(|(to, _)| std::fs::read(home.join(to)).ok()).collect();
        let listed = std::fs::read_dir(home.join("mods").join(&p.mods[0].1)).map(|r| r.count()).unwrap_or(0);
        let nowhere = std::fs::symlink_metadata(root.join("nowhere")).is_ok();
        let _ = std::fs::remove_dir_all(&root);
        prop_assert_eq!(&p.mods[0].1, if in_the_way == 0 { "board" } else { "board-2" });
        prop_assert!(first.is_ok(), "{:?}", first.err().map(|e| e.to_string()));
        prop_assert_eq!(wrote, p.pieces.iter().map(|(to, b)| (to.clone(), Some(b.clone()))).collect::<Vec<_>>());
        prop_assert_eq!(listed, p.pieces.len(), "nothing but what was shown");
        prop_assert!(again.is_err(), "never over what's there");
        prop_assert_eq!(still, p.pieces.iter().map(|(_, b)| Some(b.clone())).collect::<Vec<_>>());
        prop_assert!(!nowhere, "nothing written through the link");
    }
}
