//! Properties for the fixes to the new-Space dialog's folder handling (see each test's note).

use super::*;
use proptest::prelude::*;
use std::sync::atomic::AtomicUsize;

/// A folder's name: spaces (at the end too), a backslash, a line feed; never a `/` or a NUL.
fn name() -> impl Strategy<Value = String> {
    "[a-z文 .\\\\\n$'-]{1,8}".prop_filter("not . or ..", |n| n != "." && n != "..")
}

/// A name in a Windows path: no separator of either kind.
fn win_name() -> impl Strategy<Value = String> {
    "[A-Za-z0-9文 _.-]{1,8}"
}

/// Reads `@(…)` back as PowerShell reads single-quoted strings: any of its quote characters opens and closes one,
/// and two of them in a row inside it are one (the second). The strings, and what follows the list.
fn powershell_list(script: &str) -> Option<(Vec<String>, String)> {
    let start = script.find("@(")? + 2;
    let mut chars = script[start..].chars().peekable();
    let mut list = Vec::new();
    loop {
        if !PS_QUOTES.contains(&chars.next()?) {
            return None;
        }
        let mut s = String::new();
        loop {
            let c = chars.next()?;
            if PS_QUOTES.contains(&c) {
                match chars.peek() {
                    Some(q) if PS_QUOTES.contains(q) => s.push(chars.next()?),
                    _ => break,
                }
            } else {
                s.push(c);
            }
        }
        list.push(s);
        match chars.next()? {
            ',' => continue,
            ')' => return Some((list, chars.collect())),
            _ => return None,
        }
    }
}

// Test code, as spawn.rs's guard (which reads each file alone) sees it: it starts programs.
#[cfg(test)]
proptest! {
    // e4201129: the machine's answer is one NUL-ended record per folder, so a name holding line feeds (at its end
    // too) comes back whole, and a folder that isn't there is an empty record. Run by the machine's sh as hc would.
    #[cfg(unix)]
    #[test]
    // A name `-` alone is left out: `cd -- -` goes to $OLDPWD (reported separately, not this fix).
    fn each_folder_comes_back_whole(names in proptest::collection::vec((name().prop_filter("not -", |n| n != "-"), any::<bool>()), 1..5)) {
        static RUN: AtomicUsize = AtomicUsize::new(0);
        let home = std::env::temp_dir().join(format!("yuzora-shell-props-{}-{}", std::process::id(), RUN.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&home).unwrap();
        let home = std::fs::canonicalize(&home).unwrap();
        for (n, there) in &names {
            if *there {
                std::fs::create_dir_all(home.join(n)).unwrap();
            }
        }
        let out = std::process::Command::new("sh").arg("-c").arg(RESOLVE).arg("sh").args(names.iter().map(|(n, _)| n)).env("HOME", &home).output().unwrap();
        let _ = std::fs::remove_dir_all(&home);
        // A name drawn twice is one folder, there if either made it.
        let there = |n: &String| names.iter().any(|(m, t)| m == n && *t);
        let want: Vec<Option<String>> = names.iter().map(|(n, _)| there(n).then(|| format!("{}/{n}", home.display()))).collect();
        prop_assert_eq!(records(&String::from_utf8_lossy(&out.stdout), names.len()).ok(), Some(want));
    }

    // 940db735: a folder goes to PowerShell as a single-quoted string whatever it holds (curly quotes too): read
    // back, the list is the folders, and the script goes on as written after it.
    #[test]
    fn a_folder_is_one_string_to_powershell(folders in proptest::collection::vec("[a-z $;()`'\u{2018}\u{2019}\u{201A}\u{201B}\"]{0,10}", 1..5)) {
        let args = powershell_args(&folders);
        let script = args.last().unwrap();
        let (list, after) = powershell_list(script).expect("a list of single-quoted strings");
        prop_assert_eq!(list, folders);
        prop_assert!(after.starts_with(") {"), "{:?}", after);
    }

    // e984f2fd: a network share keeps its leading `\\` (`\\?\UNC\host\share` is `\\host\share`), with
    // separators collapsed after it; and the two spellings of a share compare equal.
    #[test]
    fn a_share_keeps_its_leading_backslashes(host in win_name(), share in win_name(), rest in proptest::collection::vec(win_name(), 0..4), doubled in any::<bool>(), trailing in any::<bool>()) {
        let sep = if doubled { r"\\" } else { r"\" };
        let tail = if trailing { sep } else { "" };
        let names = [host.clone(), share.clone()].into_iter().chain(rest.clone()).collect::<Vec<_>>();
        let want = format!(r"\\{}", names.join(r"\"));
        let plain = format!(r"\\{}{tail}", names.join(sep));
        let verbatim = format!(r"\\?\UNC\{}{tail}", names.join(sep));
        prop_assert_eq!(normalize(&plain), want.clone());
        prop_assert_eq!(normalize(&verbatim), want.clone());
        prop_assert_eq!(normalize(&want), want);
    }

    // 41b3567c: outside Windows paths a picked folder keeps its names as they are: a space at a name's end and a
    // backslash are part of it; only repeated and trailing `/` go.
    #[test]
    fn a_unix_folder_keeps_its_names(names in proptest::collection::vec(name().prop_filter("no line feed", |n| !n.contains('\n')), 1..5), doubled in any::<bool>(), trailing in any::<bool>()) {
        let sep = if doubled { "//" } else { "/" };
        let path = format!("/{}{}", names.join(sep), if trailing { "/" } else { "" });
        prop_assert_eq!(normalize(&path), format!("/{}", names.join("/")));
        prop_assert_eq!(folder_name(&path), names.last().unwrap().clone());
    }
}

/// What a dialog does with its lease.
#[derive(Clone, Debug)]
enum Step {
    /// A new dialog opens on a machine.
    Open(usize),
    /// Dialog `i` holds its lease again, right before making its Space.
    Hold(usize),
    /// Dialog `i` closes.
    Close(usize),
}

proptest! {
    // 41b3567c: each dialog holds its own lease. While one holds a machine no other gets it; closing an old dialog
    // never frees a newer one's machine; a dialog that lost its lease can't hold it again while another has it.
    #[test]
    fn each_dialog_has_its_own_lease(steps in proptest::collection::vec(prop_oneof![(0usize..2).prop_map(Step::Open), (0usize..6).prop_map(Step::Hold), (0usize..6).prop_map(Step::Close)], 1..24)) {
        static RUN: AtomicUsize = AtomicUsize::new(0);
        let run = RUN.fetch_add(1, Ordering::Relaxed);
        let machines = [format!("props-lease-{run}-a"), format!("props-lease-{run}-b")];
        // The model: each machine's holder, and each dialog's (machine, lease).
        let mut holder: [Option<u64>; 2] = [None, None];
        let mut dialogs: Vec<(usize, u64)> = Vec::new();
        for step in steps {
            match step {
                Step::Open(m) => {
                    let got = begin(&machines[m], None);
                    prop_assert_eq!(got.is_some(), holder[m].is_none(), "{:?}", step);
                    if let Some(l) = got {
                        holder[m] = Some(l);
                        dialogs.push((m, l));
                    }
                }
                Step::Hold(i) if i < dialogs.len() => {
                    let (m, l) = dialogs[i];
                    let free_or_mine = holder[m].is_none_or(|h| h == l);
                    prop_assert_eq!(begin(&machines[m], Some(l)), free_or_mine.then_some(l), "{:?}", step);
                    if free_or_mine {
                        holder[m] = Some(l);
                    }
                }
                Step::Close(i) if i < dialogs.len() => {
                    let (m, l) = dialogs[i];
                    end(&machines[m], l);
                    if holder[m] == Some(l) {
                        holder[m] = None;
                    }
                }
                _ => {}
            }
        }
        for (m, h) in machines.iter().zip(holder) {
            if let Some(l) = h {
                end(m, l);
            }
        }
    }
}
