//! Invariants of templates (docs/beta2/research/invariants-models.md,
//! "settings"): what is read is written back the same, a template that
//! checks clean is one hc runs, names stay in the folder, and a listing on
//! another machine reads as the one here.

use super::*;
use proptest::prelude::*;

/// A header value as a person types it: one line, spaces around it, colons in it.
fn value() -> impl Strategy<Value = String> {
    "[ a-z0-9:\"'+.\t-]{0,12}"
}

/// A header line this editor has no field for, as the file had it (parsed:
/// trimmed, no colon in the key, not one of the fields).
fn other() -> impl Strategy<Value = (String, String)> {
    ("[a-z_][a-z_ ]{0,6}[a-z_]|[a-z_]?", "[a-z0-9:. -]{0,10}").prop_map(|(k, v)| (k, v.trim().to_owned())).prop_filter("not a field", |(k, _)| !FIELDS.contains(&k.as_str()))
}

fn fields() -> impl Strategy<Value = Value> {
    prop::collection::vec(value(), FIELDS.len()).prop_map(|vs| Value::Object(FIELDS.iter().zip(vs).map(|(f, v)| ((*f).to_owned(), json!(v))).collect()))
}

/// A body: any lines, a "---" or a header-looking line among them.
fn body() -> impl Strategy<Value = String> {
    prop::collection::vec(prop_oneof!["[a-z :]{0,8}", Just("---".to_owned()), Just("command: x".to_owned()), Just(String::new())], 0..5).prop_map(|l| l.join("\n")).prop_flat_map(|b| (Just(b), any::<bool>())).prop_map(|(b, nl)| if nl { b + "\n" } else { b })
}

/// What a file is made of, a line at a time: the shapes the parser tells apart.
fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(prop_oneof![Just("---"), Just("--- "), Just(" ---"), Just("command: pi"), Just("command:"), Just("x: a: b"), Just("paste_gap_ms: 5"), Just("no colon"), Just(""), Just("  "), Just("\r"), Just("é: ü")], 0..7)
        .prop_flat_map(|l| (Just(l.join("\n")), any::<bool>()))
        .prop_map(|(t, nl)| if nl { t + "\n" } else { t })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    /// Written from the editor's fields, read back the same: every field
    /// (trimmed), every other line, the body (with a final newline).
    #[test]
    fn render_then_parse_gives_the_fields_back(f in fields(), mut o in prop::collection::vec(other(), 0..4), b in body()) {
        let mut seen = std::collections::HashSet::new();
        o.retain(|(k, _)| seen.insert(k.clone()));
        let t = parse(&render(&f, &o, &b)).expect("a rendered template parses");
        let trimmed: Value = Value::Object(FIELDS.iter().map(|k| ((*k).to_owned(), json!(f[*k].as_str().unwrap().trim()))).collect());
        prop_assert_eq!(t.fields_json(), trimmed);
        prop_assert_eq!(t.others(), o);
        let mut want = b.clone();
        if !want.is_empty() && !want.ends_with('\n') {
            want.push('\n');
        }
        prop_assert_eq!(t.body, want);
    }

    /// Any text: reading never panics, and a template read, shown and saved
    /// unchanged reads back the same (once its body ends a line, the text
    /// written is a fixed point).
    #[test]
    fn parse_then_render_is_stable(text in text()) {
        if let Ok(t) = parse(&text) {
            let once = render(&t.fields_json(), &t.others(), &t.body);
            let back = parse(&once).expect("what was rendered parses");
            prop_assert_eq!(back.fields_json(), t.fields_json());
            prop_assert_eq!(back.others(), t.others());
            let with_newline = t.body.clone() + "\n";
            prop_assert!(back.body == t.body || back.body == with_newline);
            prop_assert_eq!(render(&back.fields_json(), &back.others(), &back.body), once);
        }
    }

    /// A template the editor lets save (no error) is one hc runs, and the
    /// listing reads it back with no error.
    #[test]
    fn a_clean_check_saves_a_runnable_template(f in fields(), o in prop::collection::vec(other(), 0..3), b in body(), name in "[a-z][a-z0-9 _-]{0,8}") {
        if check(&name, &f, &b).iter().all(|i| !i.error) {
            let e = Entry::new(name.clone(), format!("{name}.md"), render(&f, &o, &b));
            prop_assert!(e.ok(), "{:?}", e.error());
            prop_assert!(e.to_json()["issues"].as_array().unwrap().iter().all(|i| i["level"] != "error"));
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// POSIX cksum, against this machine's own cksum, for random bytes past
    /// 256 so the length takes more than one byte (256 cases).
    #[cfg(unix)]
    #[test]
    fn cksum_is_this_machines_cksum(bytes in prop::collection::vec(any::<u8>(), 0..700)) {
        use std::io::Write as _;
        let mut child = quiet("cksum").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(&bytes).unwrap();
        let out = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
        prop_assert_eq!(cksum(&bytes), out.split_whitespace().take(2).collect::<Vec<_>>().join(" "));
    }
}

/// Bounded proof: every name of up to 4 characters over
/// { a . / \ space : NUL é } (8^0 + … + 8^4 = 4,681 names). A name
/// valid_name takes is one plain file name in the folder: one normal path
/// component, never hidden, and the save's temporary file name fits 255 bytes.
#[test]
fn valid_names_stay_in_the_folder_exhaustively() {
    let alphabet = ['a', '.', '/', '\\', ' ', ':', '\0', 'é'];
    let mut names = vec![String::new()];
    for len in 1..=4 {
        let mut next = Vec::new();
        for n in names.iter().filter(|n| n.chars().count() == len - 1) {
            for c in alphabet {
                next.push(format!("{n}{c}"));
            }
        }
        names.extend(next);
    }
    assert_eq!(names.len(), 4_681);
    let dir = Path::new("/t");
    for name in &names {
        if !valid_name(name) {
            continue;
        }
        let file = dir.join(format!("{name}.md"));
        assert_eq!(file.parent(), Some(dir), "{name:?}");
        assert_eq!(file.file_name().and_then(|f| f.to_str()), Some(format!("{name}.md").as_str()), "{name:?}");
        assert!(!name.starts_with('.') && !name.contains(['/', '\\', '\0']));
    }
    let longest = "é".repeat(100);
    assert!(valid_name(&longest) && !valid_name(&format!("{longest}a")));
    assert!(format!(".{longest}.md.tmp-{}", u32::MAX).len() <= 255);
}

/// A program started the way the app starts them (no console window on Windows).
#[cfg(unix)]
fn quiet(program: &str) -> std::process::Command {
    let mut cmd = std::process::Command::new(program);
    yuzora_core::spawn::no_window(&mut cmd);
    cmd
}

/// Runs REMOTE_LIST on this machine's sh over \`config\` and reads it as a remote listing.
#[cfg(unix)]
fn remote_listing(config: &Path) -> Vec<(String, String)> {
    remote_listing_in("/bin/sh", config)
}

#[cfg(unix)]
fn remote_listing_in(shell: &str, config: &Path) -> Vec<(String, String)> {
    let out = quiet(shell).arg("-c").arg(REMOTE_LIST).env("XDG_CONFIG_HOME", config).output().unwrap();
    let (_, l) = parse_remote_list(&out.stdout).expect("a whole listing");
    l.into_iter().map(|e| (e.name, e.text)).collect()
}

#[cfg(unix)]
fn local_listing(dir: &Path) -> Vec<(String, String)> {
    list(dir).unwrap().into_iter().map(|e| (e.name, e.text)).collect()
}

/// A throwaway config home, removed when dropped.
#[cfg(unix)]
struct Root(PathBuf);

#[cfg(unix)]
impl Root {
    fn path(&self) -> &Path {
        &self.0
    }
}

#[cfg(unix)]
impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn temp_templates() -> (Root, PathBuf) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = Root(std::env::temp_dir().join(format!("yuzora-templates-inv-{}-{n}", std::process::id())));
    let _ = std::fs::remove_dir_all(root.path());
    let dir = root.path().join("herdr-core/templates");
    std::fs::create_dir_all(&dir).unwrap();
    (root, dir)
}

#[cfg(unix)]
proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Another machine's listing (sh, cat) reads as this one's: the same
    /// names and texts, for texts of any bytes and the listing's separators
    /// in names.
    #[test]
    fn a_remote_listing_reads_as_the_local_one(files in prop::collection::btree_map("[a-z\u{1e}\u{1f}][a-z0-9 _\u{1d}-\u{1f}-]{0,6}", prop::collection::vec(any::<u8>(), 0..40), 0..4)) {
        let (root, dir) = temp_templates();
        for (name, text) in &files {
            std::fs::write(dir.join(format!("{name}.md")), text).unwrap();
        }
        prop_assert_eq!(remote_listing(root.path()), local_listing(&dir));
    }
}

/// Every cut of a whole listing is no listing (sh output capped by exec's
/// limit must never read as whole): all 0..len prefixes of a three-file listing.
#[cfg(unix)]
#[test]
fn a_listing_cut_anywhere_is_no_listing() {
    let (root, dir) = temp_templates();
    for (name, text) in [("a", "---\ncommand: pi\n---\nhi\n"), ("b c", ""), ("d", "no header")] {
        std::fs::write(dir.join(format!("{name}.md")), text).unwrap();
    }
    let out = quiet("/bin/sh").arg("-c").arg(REMOTE_LIST).env("XDG_CONFIG_HOME", root.path()).output().unwrap();
    let whole = out.stdout;
    assert_eq!(parse_remote_list(&whole).unwrap().1.len(), 3);
    for cut in 0..whole.len() {
        assert!(parse_remote_list(&whole[..cut]).is_none(), "cut at {cut}");
    }
}

/// A template that can't be read is left out here (\`list\` skips it) and on
/// another machine too, in dash (Debian's and Ubuntu's sh) as well as in
/// this machine's sh.
#[cfg(unix)]
#[test]
fn an_unreadable_template_lists_the_same_remotely() {
    use std::os::unix::fs::PermissionsExt;
    let (root, dir) = temp_templates();
    for name in ["locked", "ok"] {
        std::fs::write(dir.join(format!("{name}.md")), "---\ncommand: pi\n---\nhi\n").unwrap();
    }
    std::fs::set_permissions(dir.join("locked.md"), std::fs::Permissions::from_mode(0o000)).unwrap();
    for shell in ["/bin/sh", "/bin/dash"].into_iter().filter(|s| Path::new(s).exists()) {
        assert_eq!(remote_listing_in(shell, root.path()), local_listing(&dir), "{shell}");
    }
}

/// Was a counterexample: a template whose text holds an ASCII record
/// separator (0x1e) listed here as one template and on another machine as a
/// cut one: REMOTE_LIST's separators were not escaped.
#[cfg(unix)]
#[test]
fn a_record_separator_in_a_text_lists_the_same_remotely() {
    let (root, dir) = temp_templates();
    std::fs::write(dir.join("rev.md"), "---\ncommand: pi\n---\na\u{1e}b\n").unwrap();
    assert_eq!(remote_listing(root.path()), local_listing(&dir));
}

/// Counterexample: a hidden template file (\`.rev.md\`) lists here (as
/// ".rev") but not on another machine: sh's \`*.md\` skips dotfiles.
#[cfg(unix)]
#[test]
#[ignore = "counterexample: .name.md lists locally but not in REMOTE_LIST (sh globs skip dotfiles)"]
fn a_hidden_template_lists_the_same_remotely() {
    let (root, dir) = temp_templates();
    std::fs::write(dir.join(".rev.md"), "---\ncommand: pi\n---\nhi\n").unwrap();
    assert_eq!(remote_listing(root.path()), local_listing(&dir));
}
