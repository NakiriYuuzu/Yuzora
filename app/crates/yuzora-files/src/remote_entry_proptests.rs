//! Properties of renaming on another machine: what the fixes to it restored,
//! over generated answers and names. The script runs here through `sh`, as the
//! tests do with `on: None`.
#![cfg(unix)]

use std::os::unix::fs::MetadataExt as _;

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// A line the script may print, and what it says.
#[derive(Clone, Debug)]
enum Said {
    Word(&'static str),
    Copied(bool, u32),
    Open(usize),
    Tool(&'static str),
}

impl Said {
    fn line(&self) -> String {
        match self {
            Said::Word(word) => (*word).to_owned(),
            Said::Copied(folder, k) => format!("done {} {k}", if *folder { "folder" } else { "file" }),
            Said::Open(j) => format!("refused open {j}"),
            Said::Tool(tool) => format!("refused tool {tool}"),
        }
    }

    fn verdict(&self) -> Verdict {
        match *self {
            Said::Word("done") => Verdict::Done,
            Said::Word("exists") => Verdict::Exists,
            Said::Word("gone") => Verdict::Gone,
            Said::Word("refused nofolder") => Verdict::NoFolder,
            Said::Word("refused folder") => Verdict::FolderNotWritable,
            Said::Word("refused device") => Verdict::OtherDevice,
            Said::Word("refused rename") => Verdict::NoSafeRename,
            Said::Word("refused inside") => Verdict::IntoItself,
            Said::Word(_) => Verdict::NoTrash,
            Said::Copied(folder, k) => Verdict::Copied(folder, k),
            Said::Open(j) => Verdict::Open(j),
            Said::Tool(tool) => Verdict::NoTool(tool),
        }
    }
}

fn said() -> impl Strategy<Value = Said> {
    prop_oneof![
        prop::sample::select(vec![
            "done",
            "exists",
            "gone",
            "refused nofolder",
            "refused folder",
            "refused device",
            "refused rename",
            "refused inside",
            "refused tool trash",
        ])
        .prop_map(Said::Word),
        any::<(bool, u32)>().prop_map(|(folder, k)| Said::Copied(folder, k)),
        (1usize..1000).prop_map(Said::Open),
        prop::sample::select(TOOLS.to_vec())
            .prop_filter("a tool", |t| *t != "trash")
            .prop_map(Said::Tool),
    ]
}

/// A name the person may give: spaces, quotes, dollars, dashes, a newline.
fn name() -> impl Strategy<Value = String> {
    "[-a-z0-9 '\"$`*\n中]{1,10}".prop_filter("a name", |n| {
        n != "." && n != ".." && !["elsewhere", "nothing"].contains(&n.as_str())
    })
}

proptest! {
    #![proptest_config(config(512))]

    /// 88b363c3: only one whole line of a known shape is an answer; a tool
    /// the script does not name, an open name numbered 0, a line cut short or
    /// with more in it is none (it may or may not have been done).
    #[test]
    fn only_one_whole_line_of_a_known_shape_is_an_answer(
        said in said(),
        junk in "[a-z0-9 ]{1,6}",
        tool in "[a-z]{1,6}",
    ) {
        let (line, verdict) = (said.line(), said.verdict());
        prop_assert_eq!(parse_verdict(format!("{line}\n").as_bytes()), Some(verdict));
        prop_assert_eq!(parse_verdict(line.as_bytes()), None);
        prop_assert_eq!(parse_verdict(format!("{line} {junk}\n").as_bytes()), None);
        prop_assert_eq!(parse_verdict(format!("{junk}\n{line}\n").as_bytes()), None);
        prop_assert_eq!(parse_verdict(b"refused open 0\n"), None);
        if !TOOLS.contains(&tool.as_str()) {
            prop_assert_eq!(parse_verdict(format!("refused tool {tool}\n").as_bytes()), None);
        }
    }
}

proptest! {
    #![proptest_config(config(16))]

    /// 88b363c3, 4300dd0f: a rename never replaces and never follows what is
    /// at the new name (a file, an empty folder, a link to a folder or to
    /// nothing): it answers that the name is taken and both stay as they
    /// were. A free name takes the very entry, never a copy of it.
    #[test]
    fn a_rename_never_replaces_or_follows_what_is_at_the_new_name_and_moves_the_entry_itself(
        from_name in name(),
        to_name in name(),
        folder in any::<bool>(),
        there in prop::option::of(0u8..4),
    ) {
        prop_assume!(from_name.to_lowercase() != to_name.to_lowercase());
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join(&from_name), dir.path().join(&to_name));
        if folder {
            std::fs::create_dir(&from).unwrap();
            std::fs::write(from.join("inside"), b"in").unwrap();
        } else {
            std::fs::write(&from, b"from").unwrap();
        }
        let elsewhere = dir.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        match there {
            Some(0) => std::fs::write(&to, b"to").unwrap(),
            Some(1) => std::fs::create_dir(&to).unwrap(),
            Some(2) => std::os::unix::fs::symlink(&elsewhere, &to).unwrap(),
            Some(_) => std::os::unix::fs::symlink(dir.path().join("nothing"), &to).unwrap(),
            None => {}
        }
        let id = |p: &std::path::Path| std::fs::symlink_metadata(p).ok().map(|m| (m.dev(), m.ino()));
        let (before, target_before) = (id(&from), id(&to));
        let (f, t) = (from.to_str().unwrap(), to.to_str().unwrap());
        let done = run_act(&Act::Move(f, t), None);
        if there.is_some() {
            prop_assert_eq!(done, Err(Problem::Exists));
            prop_assert_eq!(id(&from), before);
            prop_assert_eq!(id(&to), target_before);
            prop_assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
        } else {
            prop_assert_eq!(done, Ok(()));
            prop_assert_eq!(id(&from), None);
            prop_assert_eq!(id(&to), before);
        }
        let mut left: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        let mut want = vec!["elsewhere".to_owned(), to_name.clone()];
        if there.is_some() {
            want.push(from_name.clone());
        }
        want.sort();
        prop_assert_eq!(left, want);
    }
}
