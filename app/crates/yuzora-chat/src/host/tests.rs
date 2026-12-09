use super::*;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The scripts run here, as machine.exec would run them there.
pub(super) fn run(argv: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new(argv[0]).args(&argv[1..]).output().ok()?;
    out.status.success().then_some(out.stdout)
}

/// Machines that run the scripts here: with sh, and with dash (many Linux machines' sh) where it is.
fn machines() -> Vec<Core> {
    ["sh", "/bin/dash"]
        .into_iter()
        .filter(|s| !s.starts_with('/') || Path::new(s).exists())
        .map(|shell| {
            let mut c = Core::new(hc::Bin::at(PathBuf::from("/nonexistent/hc")), Some("box".into()));
            c.here = Some(shell);
            c
        })
        .collect()
}

/// A machine whose scripts run on this computer, with home as its home.
pub(crate) fn machine_here(on: &str, home: &Path) -> Core {
    let mut c = Core::new(hc::Bin::at(PathBuf::from("/nonexistent/hc")), Some(on.into()));
    c.here = Some("sh");
    *c.home.lock().unwrap() = Some(home.to_path_buf());
    c
}

static CASE: AtomicUsize = AtomicUsize::new(0);

fn temp(what: &str) -> PathBuf {
    let n = CASE.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("yzc-host-{what}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // As the scripts see it: /tmp is a link on macOS.
    std::fs::canonicalize(&dir).unwrap()
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// Entries as (path, whole seconds, folder), in order: another machine says no more.
fn plainly(mut e: Vec<Entry>) -> Vec<(PathBuf, u64, bool)> {
    e.sort_by(|a, b| a.path.cmp(&b.path));
    e.into_iter().map(|e| (e.path, secs(e.modified), e.dir)).collect()
}

#[test]
fn etime_reads_every_form() {
    assert_eq!(parse_etime("05:07"), Some(Duration::from_secs(307)));
    assert_eq!(parse_etime("01:58:15"), Some(Duration::from_secs(7095)));
    assert_eq!(parse_etime("2-01:00:00"), Some(Duration::from_secs(176_400)));
    assert_eq!(parse_etime(""), None);
}

#[test]
fn a_read_starts_where_it_left_off_over_again_or_at_the_tail() {
    assert_eq!(start_of(100, 40, 1000), 40);
    assert_eq!(start_of(30, 40, 1000), 0, "it got shorter");
    assert_eq!(start_of(5000, 0, 1000), 4000, "a long file from its tail");
    assert_eq!(start_of(30, 40, 10), 20, "shorter and long");
}

#[test]
fn windows_folders_are_the_same_in_any_case_and_with_either_slash() {
    assert!(same_dir(r"C:\Users\me\proj", "c:/users/ME/proj/"));
    assert!(same_dir(r"\\?\C:\Users\me", r"C:\Users\me"));
    assert!(!same_dir("/home/me/Proj", "/home/me/proj"), "POSIX paths are what they say");
    assert_eq!(plain(r"\\?\UNC\server\share"), r"\\server\share");
}

/// Bug guard for every script: another machine answers as this computer does.
#[test]
fn another_machine_reads_as_this_computer_does() {
    for c in machines() {
        let root = temp("same");
        let c = &c;
        put(&root.join("a.jsonl"), "{\"type\":\"session\",\"cwd\":\"/x\"}\nsecond\n");
        put(&root.join("dir with space/b.jsonl"), "{}\n");
        put(&root.join("dir with space/x.md"), "");
        put(&root.join("other/b.jsonl"), "{}\n");
        std::fs::create_dir_all(root.join("empty")).unwrap();

        assert_eq!(plainly(c.list(&root)), plainly(LOCAL.list(&root)));
        assert_eq!(plainly(c.each(&root, "b.jsonl")), plainly(LOCAL.each(&root, "b.jsonl")));
        assert_eq!(plainly(c.list(&root.join("empty"))), vec![]);
        assert_eq!(plainly(c.list(&root.join("nowhere"))), vec![]);
        assert_eq!(c.modified(&root.join("a.jsonl")).map(secs), LOCAL.modified(&root.join("a.jsonl")).map(secs));
        assert_eq!(c.modified(&root.join("nowhere")), None);
        assert_eq!(c.read(&root.join("a.jsonl")), LOCAL.read(&root.join("a.jsonl")));
        assert_eq!(c.read(&root.join("nowhere")), None);
        assert_eq!(c.read(&root.join("empty")), None, "a folder isn't read");
        assert_eq!(c.first_line(&root.join("a.jsonl")), LOCAL.first_line(&root.join("a.jsonl")));
        assert_eq!(c.first_line(&root.join("a.jsonl")).unwrap()["cwd"], "/x");
        let link = root.join("link");
        std::os::unix::fs::symlink(root.join("other"), &link).unwrap();
        let link = link.to_str().unwrap();
        assert_eq!(c.real(link), LOCAL.real(link));
        assert_eq!(c.real(link).as_deref(), root.join("other").to_str());
        assert_eq!(c.real("/nowhere/at/all"), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn a_growing_file_is_read_in_pieces_as_here() {
    for c in machines() {
        let root = temp("grow");
        let c = &c;
        let f = root.join("t.jsonl");
        let text: String = (0..200).map(|i| format!("line {i} ✓\n")).collect();
        put(&f, &text);
        let len = text.len() as u64;
        for (from, tail) in [(0, 1 << 20), (0, 100), (37, 1 << 20), (len, 1 << 20), (len + 5, 1 << 20), (len + 5, 64)] {
            assert_eq!(c.read_from(&f, from, tail), LOCAL.read_from(&f, from, tail), "from {from}, tail {tail}");
        }
        assert_eq!(c.read_from(&root.join("nowhere"), 0, 10), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn a_long_read_there_comes_in_pieces_that_add_up() {
    for c in machines() {
        let root = temp("cap");
        let c = &c;
        let f = root.join("t.jsonl");
        let data: Vec<u8> = (0..READ_CAP + 12_345).map(|i| b'a' + (i % 26) as u8).collect();
        std::fs::write(&f, &data).unwrap();
        let mut got = Vec::new();
        let mut from = 0;
        loop {
            let ch = c.read_from(&f, from, u64::MAX).unwrap();
            assert!(ch.bytes.len() as u64 <= READ_CAP);
            if ch.bytes.is_empty() {
                break;
            }
            from = ch.start + ch.bytes.len() as u64;
            got.extend(ch.bytes);
        }
        assert_eq!(got, data);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn skills_prompts_and_settings_are_read_there_in_one_go() {
    for c in machines() {
        let root = temp("heads");
        let c = &c;
        put(&root.join("skills/one/SKILL.md"), "---\nname: one\ndescription: First\n---\nbody");
        put(&root.join("skills/two words/SKILL.md"), "---\ndescription: Two\n---\n");
        put(&root.join("skills/not-a-skill/README.md"), "x");
        put(&root.join("prompts/fix.md"), "# Fix it\n");
        put(&root.join("prompts/notes.txt"), "x");
        let long = "y".repeat(9000);
        put(&root.join("prompts/long.md"), &long);
        let jobs = vec![
            (Shape::Skill, root.join("skills")),
            (Shape::Prompt, root.join("prompts")),
            (Shape::Prompt, root.join("nowhere")),
            (Shape::Skill, root.join("prompts")),
        ];
        let sorted = |mut v: Vec<Vec<(String, String)>>| {
            v.iter_mut().for_each(|j| j.sort());
            v
        };
        let there = sorted(c.heads(&jobs));
        assert_eq!(there, sorted(LOCAL.heads(&jobs)));
        assert_eq!(there[0].len(), 2);
        assert_eq!(there[1].iter().find(|(n, _)| n == "long").unwrap().1.len(), 8192);
        let files = [root.join("prompts/fix.md"), root.join("nowhere.json"), root.join("skills/one/SKILL.md")];
        assert_eq!(c.read_all(&files), LOCAL.read_all(&files));
        assert_eq!(c.read_all(&files)[1], None);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn a_folder_is_indexed_there_as_here_for_what_its_gitignore_says() {
    for c in machines() {
        let root = temp("index");
        let c = &c;
        put(&root.join(".gitignore"), "# built\ntarget/\n/out\n*.log\nnode_modules\ndocs/gen/\n!keep.log\n");
        for f in [
            "src/main.rs",
            "src/deep/a b.rs",
            "target/debug/x",
            "out/y",
            "sub/out/kept",
            "app.log",
            "keep.log",
            "node_modules/p/index.js",
            "docs/gen/z.md",
            "docs/readme.md",
            ".hidden/h",
            ".git/HEAD",
        ] {
            put(&root.join(f), "");
        }
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        let there = sorted(c.index(&root));
        assert_eq!(there, sorted(LOCAL.index(&root)));
        assert!(there.contains(&"sub/out/kept".to_string()), "/out is the root's only");
        assert!(there.contains(&"keep.log".to_string()));
        assert!(!there.iter().any(|p| p.starts_with(".git/") || p.starts_with("target") || p.ends_with("app.log")));
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn processes_are_asked_there_as_here() {
    for c in machines() {
        let c = &c;
        let me = i64::from(std::process::id());
        let start = c.process_start(me).expect("when this process started");
        let age = std::time::SystemTime::now().duration_since(start).expect("started before now");
        assert!(age < Duration::from_secs(24 * 3600), "{age:?}");
        assert_eq!(c.process_start(2_000_000_042), None);
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let kid = i64::from(child.id());
        assert!(c.children(me).contains(&kid), "{:?}", c.children(me));
        let root = temp("open");
        let f = root.join("held.jsonl");
        put(&f, "");
        let _held = std::fs::File::open(&f).unwrap();
        let open = c.open_paths(me);
        assert!(open.iter().any(|p| Path::new(p) == f), "{open:?}");
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// An "hc" that writes each request beside it and answers with the JSON in answer.
fn fake_hc(dir: &Path) -> PathBuf {
    let script = r#"#!/bin/sh
while IFS= read -r line; do
  printf '%s\n' "$line" >> 'DIR/requests'
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$(cat 'DIR/answer')"
done
"#;
    let bin = dir.join("hc");
    std::fs::write(&bin, script.replace("DIR", &dir.to_string_lossy())).unwrap();
    std::fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    bin
}

#[test]
fn a_look_there_is_one_machine_exec_of_sh_with_its_output_decoded() {
    let dir = temp("exec");
    let c = Core::new(hc::Bin::at(fake_hc(&dir)), Some("box".into()));
    let answer = |v: Value| std::fs::write(dir.join("answer"), v.to_string()).unwrap();
    answer(json!({"code": 0, "stdout": "aGVsbG8gw7w=", "stderr": "", "ms": 1, "timed_out": false, "truncated": false}));
    assert_eq!(c.read(Path::new("/home/me/a b.json")).as_deref(), Some("hello ü"));
    let req: Value =
        serde_json::from_str(std::fs::read_to_string(dir.join("requests")).unwrap().lines().last().unwrap()).unwrap();
    assert_eq!(req["method"], "machine.exec");
    let p = &req["params"];
    assert_eq!(p["on"], "box");
    assert_eq!(p["argv"][0], "sh");
    assert_eq!(p["argv"][1], "-c");
    assert_eq!(
        p["argv"].as_array().unwrap().last().unwrap(),
        "/home/me/a b.json",
        "a path is an argument, never script"
    );
    answer(json!({"code": 3, "stdout": "", "stderr": ""}));
    assert_eq!(c.read(Path::new("/x")), None, "it failed there");
    answer(json!({"code": 0, "stdout": "L2hvbWUvbWU="}));
    assert_eq!(c.home(), Some(PathBuf::from("/home/me")));
    answer(json!({"code": 0, "stdout": "L2Vsc2V3aGVyZQ=="}));
    assert_eq!(c.home(), Some(PathBuf::from("/home/me")), "asked once");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Bug: a folder whose first entry (in glob order) was a broken link listed as empty there,
/// hiding the transcripts after it.
#[test]
fn a_broken_link_first_in_a_folder_hides_nothing_there() {
    for c in machines() {
        let root = temp("broken");
        std::os::unix::fs::symlink(root.join("gone"), root.join("a-broken")).unwrap();
        put(&root.join("b.jsonl"), "{}\n");
        put(&root.join("s/c/b.jsonl"), "{}\n");
        std::os::unix::fs::symlink(root.join("gone"), root.join("s/a-broken")).unwrap();
        let listed = plainly(c.list(&root));
        assert_eq!(listed, plainly(LOCAL.list(&root)));
        assert!(listed.iter().any(|(p, _, _)| p.ends_with("b.jsonl")), "{listed:?}");
        assert_eq!(plainly(c.each(&root.join("s"), "b.jsonl")), plainly(LOCAL.each(&root.join("s"), "b.jsonl")));
        assert_eq!(c.each(&root.join("s"), "b.jsonl").len(), 1);
        let only = temp("only-broken");
        std::os::unix::fs::symlink(only.join("gone"), only.join("x")).unwrap();
        assert_eq!(plainly(c.list(&only)), vec![], "a folder with only a broken link");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&only);
    }
}

/// An "hc" for a Windows machine: sh can't be started there (as herdr-core says), and
/// anything else answers with the JSON in answer.
fn windows_hc(dir: &Path) -> PathBuf {
    let script = r#"#!/bin/sh
while IFS= read -r line; do
  printf '%s\n' "$line" >> 'DIR/requests'
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case $line in
    *'"argv":["sh"'*) printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"cannot start sh: program not found"}}\n' "$id";;
    *) printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$(cat 'DIR/answer')";;
  esac
done
"#;
    let bin = dir.join("hc");
    std::fs::write(&bin, script.replace("DIR", &dir.to_string_lossy())).unwrap();
    std::fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    bin
}

/// Bug: a Space on a Windows machine had no chat: every look there was an sh script.
#[test]
fn a_windows_machine_is_asked_in_powershell_once_it_has_no_sh() {
    use base64::Engine as _;
    let dir = temp("windows");
    let c = Core::new(hc::Bin::at(windows_hc(&dir)), Some("pc".into()));
    let answer = |out: &str| {
        let stdout = base64::engine::general_purpose::STANDARD.encode(out);
        std::fs::write(dir.join("answer"), json!({"code": 0, "stdout": stdout}).to_string()).unwrap();
    };
    let requests = || -> Vec<Value> {
        std::fs::read_to_string(dir.join("requests")).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    };
    let script = |r: &Value| {
        let argv: Vec<String> = r["params"]["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect();
        assert_eq!(argv[..5], ["powershell.exe", "-NoLogo", "-NoProfile", "-NonInteractive", "-EncodedCommand"]);
        let wide = base64::engine::general_purpose::STANDARD.decode(&argv[5]).unwrap();
        String::from_utf16(&wide.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap()
    };
    answer(r"C:\Users\me");
    assert_eq!(c.home(), Some(PathBuf::from(r"C:\Users\me")));
    let r = requests();
    assert_eq!((r.len(), r[0]["params"]["argv"][0].as_str()), (2, Some("sh")), "sh first, then PowerShell");
    assert!(script(&r[1]).contains("$env:USERPROFILE"));
    assert_eq!(r[1]["params"]["on"], "pc");

    answer("hello ü");
    assert_eq!(c.read(Path::new("C:/Users/me/a b.json")).as_deref(), Some("hello ü"));
    let r = requests();
    assert_eq!(r.len(), 3, "known to be Windows: no sh again");
    let b64 = base64::engine::general_purpose::STANDARD.encode("C:/Users/me/a b.json");
    assert!(script(&r[2]).contains(&format!("D '{b64}'")), "the path rides as base64");

    answer("1765260000 directory/proj\n1765260001 regular file/t.jsonl\n");
    let listed = plainly(c.list(Path::new(r"C:\Users\me")));
    assert_eq!(listed.len(), 2);
    assert!(listed.contains(&(PathBuf::from(r"C:\Users\me").join("proj"), 1_765_260_000, true)));

    answer("4 1\n10 4\n11 10\n12 99\n");
    assert_eq!(c.children(4), [10]);
    assert_eq!(c.descendants(4), [10, 11]);
    answer("1765260000");
    assert_eq!(c.process_start(10), Some(UNIX_EPOCH + Duration::from_secs(1_765_260_000)));
    let before = requests().len();
    assert_eq!(c.open_paths(10), Vec::<String>::new());
    assert_eq!(requests().len(), before, "nothing to ask: Windows lists no process's open files");
    let _ = std::fs::remove_dir_all(&dir);
}
