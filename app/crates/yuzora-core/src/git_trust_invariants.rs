//! Invariants of the trust gate, each checked over a stated bound
//! (docs/beta2/research/invariants-security.md): exhaustively over a small
//! domain, or over seeded random cases where the domain isn't small. git's
//! own readings are modelled from its source (transport.c, config.c,
//! parse.c) where a check needs them, and asked of the real git where it can.

use super::*;

// The module is test-only already (its `mod` line says so); the items that
// start a program say it again for spawn.rs's audit, which reads each file alone.

/// Every concatenation of at most `max` items of `alphabet` (the empty one too).
pub(super) fn strings(alphabet: &[&str], max: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = vec![String::new()];
    for _ in 0..max {
        last = last.iter().flat_map(|s| alphabet.iter().map(move |a| format!("{s}{a}"))).collect();
        all.extend(last.iter().cloned());
    }
    all
}

/// Every ASCII case of each word.
fn cases(words: &[&str]) -> Vec<String> {
    let mut all = Vec::new();
    for w in words {
        let b = w.as_bytes();
        for mask in 0u32..(1 << b.len()) {
            all.push(b.iter().enumerate().map(|(i, c)| if mask >> i & 1 == 1 { c.to_ascii_uppercase() as char } else { *c as char }).collect());
        }
    }
    all
}

/// A seeded xorshift: the same cases on every run.
pub(super) struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// In 0..n; 0 when n is 0.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

// ---- git, as its source reads these (git 2.4x) ----

/// transport.c `transport_get`: whether git hands `url` to a remote helper
/// other than its own curl ones (`git-remote-http(s)`, `-ftp(s)`).
fn git_starts_helper(url: &str) -> bool {
    let b = url.as_bytes();
    let mut p = 0;
    // is_urlschemechar(p == url, *p)
    while p < b.len() && (b[p].is_ascii_alphanumeric() || (p > 0 && b"+-.".contains(&b[p]))) {
        p += 1;
    }
    if b[p..].starts_with(b"::") {
        return true;
    }
    // "git-over-rsync is no longer supported": it dies.
    if url.starts_with("rsync:") {
        return false;
    }
    if !git_is_url(url) || ["file://", "git://", "ssh://", "git+ssh://", "ssh+git://"].iter().any(|s| url.starts_with(s)) {
        return false;
    }
    // "Unknown protocol in URL. Pass to external handler": git-remote-<up to the colon>.
    let scheme = &url[..url.find(':').unwrap_or(url.len())];
    !["http", "https", "ftp", "ftps"].contains(&scheme)
}

/// url.c `is_url`.
fn git_is_url(url: &str) -> bool {
    let b = url.as_bytes();
    if b.first().is_none_or(|c| !c.is_ascii_alphanumeric()) {
        return false;
    }
    let mut i = 1;
    while i < b.len() && b[i] != b':' {
        if !(b[i].is_ascii_alphanumeric() || b"+-.".contains(&b[i])) {
            return false;
        }
        i += 1;
    }
    b[i..].starts_with(b"://")
}

/// config.c `git_config_bool`: the value, or None where git dies on it.
fn git_bool(v: &str) -> Option<bool> {
    git_bool_text(v).or_else(|| git_int(v).map(|n| n != 0))
}

/// `git_parse_maybe_bool_text` (a value, not a key alone).
fn git_bool_text(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "" | "false" | "no" | "off" => Some(false),
        "true" | "yes" | "on" => Some(true),
        _ => None,
    }
}

/// `git_config_maybe_bool`'s reading: a boolean, or None for a path (core.fsmonitor's hook).
fn git_maybe_bool(v: &str) -> Option<bool> {
    git_bool(v)
}

/// parse.c `git_parse_int`: strtoimax(base 0) and a k/m/g unit, in int's
/// range; None where it fails (git_config_int then dies).
fn git_int(v: &str) -> Option<i64> {
    let b = v.as_bytes();
    let mut i = 0;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let negative = match b.get(i) {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    let (radix, start) = match (b.get(i), b.get(i + 1), b.get(i + 2)) {
        (Some(b'0'), Some(b'x' | b'X'), Some(c)) if c.is_ascii_hexdigit() => (16, i + 2),
        (Some(b'0'), _, _) => (8, i),
        _ => (10, i),
    };
    let mut j = start;
    let mut n: i128 = 0;
    while let Some(d) = b.get(j).and_then(|c| (*c as char).to_digit(radix)) {
        n = n * i128::from(radix) + i128::from(d);
        if n > i128::from(i64::MAX) + 1 {
            return None;
        }
        j += 1;
    }
    if j == start {
        return None;
    }
    let unit: i128 = match v[j..].to_ascii_lowercase().as_str() {
        "" => 1,
        "k" => 1 << 10,
        "m" => 1 << 20,
        "g" => 1 << 30,
        _ => return None,
    };
    let n = if negative { -n } else { n } * unit;
    (i128::from(i32::MIN)..=i128::from(i32::MAX)).contains(&n).then_some(n as i64)
}

// ---- remote helpers ----

/// The tokens URLs are made of below: scheme characters, the separators,
/// and the schemes git serves itself or treats apart.
const URL_TOKENS: [&str; 16] = ["a", "Z", "1", "+", "-", ".", ":", "/", "ssh", "http", "HTTPS", "file", "ext", "rsync", "git+ssh", "ftps"];

#[test]
fn names_helper_is_gits_own_choice_of_a_remote_helper() {
    // Bound: every URL of at most 5 tokens of URL_TOKENS (1,118,481 URLs).
    let all = strings(&URL_TOKENS, 5);
    assert_eq!(all.len(), 1_118_481);
    for url in &all {
        let (git, gate) = (git_starts_helper(url), names_helper(url));
        assert!(!git || gate, "git starts a remote helper for {url:?}; the gate doesn't count it");
        assert!(git || !gate || url.starts_with("rsync:"), "{url:?} counted, though git starts no helper for it");
    }
}

#[test]
fn an_insteadof_a_url_can_complete_into_a_helper_counts() {
    // `url.<to>.insteadOf` makes `<to><rest>` of a URL, the rest whatever
    // the URL had. Bound: every `to` of at most 4 tokens (69,905) with every
    // rest of at most 3 characters of 6 (259).
    let rests = strings(&["a", "+", "-", ".", ":", "/"], 3);
    for to in strings(&URL_TOKENS, 4) {
        if may_name_helper(&to) {
            continue;
        }
        for rest in &rests {
            assert!(!names_helper(&format!("{to}{rest}")), "url.{to}.insteadof not counted, yet {to}{rest} names a helper");
        }
    }
}

// ---- booleans and exempt values ----

/// Characters values are made of below: digits, units, signs, a space and
/// pieces of git's words.
const VALUE_CHARS: [&str; 14] = ["0", "1", "x", "k", "M", "+", "-", " ", "8", "n", "o", "T", "!", "e"];

#[test]
fn a_value_the_gate_reads_as_false_is_never_true_to_git() {
    // remote.<name>.promisor: false means no partial clone, so no lazy fetch.
    // Bound: every value of at most 5 of VALUE_CHARS (579,195), every case of git's words.
    let words = cases(&["true", "false", "yes", "no", "on", "off", "0k", "0x0"]);
    for v in strings(&VALUE_CHARS, 5).iter().chain(&words) {
        if !git_true(v) {
            assert_ne!(git_bool(v), Some(true), "git_true({v:?}) is false, git reads it as true");
        }
    }
}

#[test]
fn values_exempt_from_the_gate_run_nothing() {
    // core.fsmonitor runs a hook unless git reads a boolean; a submodule's
    // update runs a command only after `!`. Bound: every value of at most 4
    // of VALUE_CHARS (41,371) and every case of the exempt words.
    let words = cases(&["true", "false", "yes", "no", "on", "off", "checkout", "rebase", "merge", "none", "1", "0", ""]);
    for v in strings(&VALUE_CHARS, 4).iter().chain(&words) {
        if !names_program("core.fsmonitor", v) {
            assert!(git_maybe_bool(v).is_some(), "core.fsmonitor={v:?} exempt, git runs it as a hook");
        }
        if !names_program("submodule.x.update", v) {
            assert!(!v.starts_with('!'), "submodule.x.update={v:?} exempt, git runs it");
        }
    }
    // A key alone reads as "true" (repo_keys): git's builtin daemon, no hook.
    assert!(!names_program("core.fsmonitor", "true"));
}

// ---- folder ids ----

#[test]
fn folder_ids_tell_folders_apart() {
    // Bound: here and every machine of 1 to 3 characters of {a, -, .} (39);
    // every top "/" + at most 3 of {a, :, /} (40) and "C:/" + at most 2 (13).
    let tops: Vec<String> = strings(&["a", ":", "/"], 3).iter().map(|s| format!("/{s}")).chain(strings(&["a", ":", "/"], 2).iter().map(|s| format!("C:/{s}"))).collect();
    let machines: Vec<Option<String>> = std::iter::once(None).chain(strings(&["a", "-", "."], 3).into_iter().filter(|m| !m.is_empty()).map(Some)).collect();
    assert_eq!((machines.len(), tops.len()), (40, 53));
    let mut seen = HashMap::new();
    for m in &machines {
        for t in &tops {
            if let Some(before) = seen.insert(folder_id(m.as_deref(), t), (m.clone(), t.clone())) {
                panic!("{before:?} and {:?} share an id", (m, t));
            }
        }
    }
    // The bound's assumption: no ':' in a machine's name. With one, two folders share an id.
    assert_eq!(folder_id(Some("a:/x"), "/y"), folder_id(Some("a"), "/x:/y"));
}

// ---- the scan's answer ----

/// Records the scan's answer may hold, for the layout.
const RECORDS: [(&str, &str); 12] = [
    ("sub", ""),
    ("sub", "s"),
    ("legacy", ".git/remotes"),
    ("dirs", "/g\n/c"),
    ("dirs", "/g"),
    ("index", "sha1\n."),
    ("index", "sha256\n."),
    ("index", "sha1\n/g/sharedindex.0\n."),
    ("links", ""),
    ("err", "x"),
    ("local", "filter.a.clean\nx"),
    ("end", SCAN),
];

/// What makes a layout plain: the top's own records only (its `sub` first,
/// remote files, one `dirs`, one index read alone), the scan's end aside
/// (the script prints it last; it never stands for a repository).
fn plain_by_rule(records: &[(&str, &str)]) -> bool {
    let records: Vec<&(&str, &str)> = records.iter().filter(|r| **r != ("end", SCAN)).collect();
    let Some((first, rest)) = records.split_first() else { return false };
    let (mut dirs, mut index) = (0, 0);
    for r in rest {
        match **r {
            ("legacy", _) => {}
            ("dirs", d) if d.contains('\n') => dirs += 1,
            ("index", "sha1\n.") | ("index", "sha256\n.") => index += 1,
            _ => return false,
        }
    }
    **first == ("sub", "") && dirs == 1 && index == 1
}

#[test]
fn only_the_tops_own_records_make_a_layout_plain() {
    // Bound: every sequence of at most 5 of the 12 RECORDS (271,453), each ended as a whole scan ends.
    let mut seqs: Vec<Vec<usize>> = vec![vec![]];
    let mut last = seqs.clone();
    for _ in 0..5 {
        last = last.iter().flat_map(|s| (0..RECORDS.len()).map(move |r| [s.clone(), vec![r]].concat())).collect();
        seqs.extend(last.iter().cloned());
    }
    assert_eq!(seqs.len(), 271_453);
    for seq in seqs {
        let mut records: Vec<(&str, &str)> = seq.iter().map(|r| RECORDS[*r]).collect();
        records.push(("end", SCAN));
        let bytes: Vec<u8> = records.iter().flat_map(|(a, b)| [a.as_bytes(), b"\0", b.as_bytes(), b"\0"].concat()).collect();
        assert!(scanned_to_the_end(&bytes));
        assert_eq!(plain_layout(&bytes).is_some(), plain_by_rule(&records), "{records:?}");
    }
}

/// A scratch folder (real path) and `git` run in it.
#[cfg(unix)]
fn scratch(name: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("yuzora-trust-inv-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let top = std::fs::canonicalize(&dir).unwrap().to_string_lossy().into_owned();
    (dir, top)
}

#[cfg(test)]
#[cfg(unix)]
fn git_in(at: &str, args: &[&str]) -> String {
    let out = std::process::Command::new("git").args(["-c", "user.name=a", "-c", "user.email=a@b", "-c", "commit.gpgSign=false", "-c", "protocol.file.allow=always"]).args(args).current_dir(at).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// The scan's whole answer at `top` and what it reads as.
#[cfg(test)]
#[cfg(unix)]
fn scan_at(top: &str) -> ((i32, Vec<u8>), Vec<String>) {
    let mut raw = None;
    let keys = repo_programs(|args| {
        let out = std::process::Command::new("git").args(READ_FLAGS).args(args).current_dir(top).output()?;
        let answer = whole(out.status.code().unwrap_or(-1), out.stdout);
        raw = Some(answer.clone());
        Ok::<_, std::io::Error>(answer)
    })
    .unwrap();
    (raw.unwrap(), keys)
}

#[cfg(unix)]
#[test]
fn every_answer_cut_short_keeps_the_gate_shut() {
    // Bound: every strict prefix of the whole answers of three repos: plain,
    // with a checked-out submodule, with a program key in the submodule.
    let (dir, top) = scratch("prefix");
    let sub = format!("{top}/s");
    std::fs::create_dir_all(&sub).unwrap();
    git_in(&sub, &["init", "-q"]);
    std::fs::write(format!("{sub}/f"), "x\n").unwrap();
    git_in(&sub, &["add", "f"]);
    git_in(&sub, &["commit", "-qm", "s"]);
    let main = format!("{top}/m");
    std::fs::create_dir_all(&main).unwrap();
    git_in(&main, &["init", "-q"]);
    std::fs::write(format!("{main}/f"), "x\n").unwrap();
    git_in(&main, &["add", "f"]);
    git_in(&main, &["commit", "-qm", "m"]);
    let mut answers = vec![(scan_at(&main), Vec::<String>::new())];
    git_in(&main, &["submodule", "add", "-q", &sub, "s"]);
    answers.push((scan_at(&main), vec![]));
    git_in(&format!("{main}/s"), &["config", "filter.x.clean", "cat"]);
    answers.push((scan_at(&main), vec!["s: filter.x.clean".into()]));
    for (((code, out), keys), expected) in answers {
        assert_eq!((code, &keys), (0, &expected), "the whole answer");
        for cut in 0..out.len() {
            let keys = repo_programs(|_| Ok::<_, ()>((0, out[..cut].to_vec()))).unwrap();
            assert!(keys.iter().any(|k| k.ends_with(UNREADABLE)), "cut at {cut} of {}: {keys:?}", out.len());
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// ---- the index reader ----

/// Index files git wrote: versions 2, 3 (extended flags) and 4, with a gitlink, both hashes.
#[cfg(unix)]
fn git_written_indexes(top: &str) -> Vec<(Vec<u8>, usize)> {
    let mut all = Vec::new();
    for (i, (format, version)) in [("sha1", "2"), ("sha1", "3"), ("sha1", "4"), ("sha256", "2"), ("sha256", "4")].iter().enumerate() {
        let at = format!("{top}/i{i}");
        std::fs::create_dir_all(&at).unwrap();
        git_in(&at, &["init", "-q", &format!("--object-format={format}")]);
        let blob = git_in(&at, &["hash-object", "-w", "--stdin"]);
        let id_len = blob.len() / 2;
        let link = "1".repeat(blob.len());
        let info = format!("100644 {blob}\ta\n160000 {link}\tsub/x\n100755 {blob}\tdeep/er/path/than/that\n");
        index_info(&at, &info);
        if *version == "3" {
            git_in(&at, &["update-index", "--skip-worktree", "a"]);
        }
        git_in(&at, &["update-index", "--index-version", version]);
        all.push((std::fs::read(format!("{at}/.git/index")).unwrap(), id_len));
    }
    all
}

#[cfg(test)]
#[cfg(unix)]
fn index_info(at: &str, info: &str) {
    use std::io::Write as _;
    let mut child = std::process::Command::new("git").args(["update-index", "--add", "--index-info"]).current_dir(at).stdin(std::process::Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(info.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
}

#[cfg(unix)]
#[test]
fn the_index_reader_ends_on_any_bytes() {
    // Bound: 20,000 seeded random byte strings (half with an index header),
    // and 4,000 seeded mutations of each of five indexes git wrote; each read
    // with both id lengths. A panic or a hang fails the test.
    let (dir, top) = scratch("index-fuzz");
    let real = git_written_indexes(&top);
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..20_000 {
        let mut bytes: Vec<u8> = (0..rng.below(300)).map(|_| rng.next() as u8).collect();
        if rng.below(2) == 0 {
            let head = [b"DIRC".as_slice(), &(2 + rng.below(3) as u32).to_be_bytes(), &(rng.below(4) as u32).to_be_bytes()].concat();
            bytes.splice(0..0, head);
        }
        for id_len in [20, 32] {
            let _ = index_read(&bytes, id_len);
            let _ = index_stands_alone(&bytes, id_len);
        }
    }
    for (index, id_len) in &real {
        assert_eq!(index_read(index, *id_len).map(|(_, link)| link), Some(true), "git's own index reads, its gitlink found");
        for _ in 0..4_000 {
            let mut bytes = index.clone();
            for _ in 0..1 + rng.below(3) {
                match rng.below(4) {
                    0 if !bytes.is_empty() => {
                        let at = rng.below(bytes.len());
                        bytes[at] = rng.next() as u8;
                    }
                    1 => bytes.truncate(rng.below(bytes.len() + 1)),
                    2 => {
                        let at = rng.below(bytes.len() + 1);
                        bytes.insert(at, rng.next() as u8);
                    }
                    _ if !bytes.is_empty() => {
                        bytes.remove(rng.below(bytes.len()));
                    }
                    _ => {}
                }
            }
            for id_len in [20, 32] {
                let _ = index_read(&bytes, id_len);
                let _ = index_stands_alone(&bytes, id_len);
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn the_index_reader_finds_a_gitlink_where_git_lists_one() {
    // Bound: 60 seeded random indexes git wrote (0 to 6 entries of 4 modes,
    // paths of 1 to 3 parts, versions 2 to 4, SHA-1 and SHA-256, some split);
    // each against `git ls-files -s` where it stands alone.
    let (dir, top) = scratch("index-diff");
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for case in 0..60 {
        let at = format!("{top}/c{case}");
        std::fs::create_dir_all(&at).unwrap();
        let format = ["sha1", "sha256"][rng.below(2)];
        git_in(&at, &["init", "-q", &format!("--object-format={format}")]);
        let blob = git_in(&at, &["hash-object", "-w", "--stdin"]);
        let id_len = blob.len() / 2;
        let mut info = String::new();
        let mut paths = std::collections::BTreeSet::new();
        for _ in 0..rng.below(7) {
            let parts: Vec<String> = (0..1 + rng.below(3)).map(|_| ["a", "bb", "c.txt", "long-name-of-a-part", "x"][rng.below(5)].to_owned()).collect();
            let path = parts.join("/");
            // One name can't be both a file and a folder in an index.
            if paths.iter().any(|p: &String| p.starts_with(&format!("{path}/")) || path.starts_with(&format!("{p}/")) || *p == path) {
                continue;
            }
            paths.insert(path.clone());
            let mode = ["100644", "100755", "120000", "160000"][rng.below(4)];
            let id = if mode == "160000" { "2".repeat(blob.len()) } else { blob.clone() };
            info.push_str(&format!("{mode} {id}\t{path}\n"));
        }
        index_info(&at, &info);
        let version = ["2", "3", "4"][rng.below(3)];
        git_in(&at, &["update-index", "--index-version", version]);
        let split = rng.below(4) == 0;
        if split {
            git_in(&at, &["update-index", "--split-index"]);
        }
        let bytes = std::fs::read(format!("{at}/.git/index")).unwrap();
        let listed = git_in(&at, &["ls-files", "-s"]);
        let git_says = listed.lines().any(|l| l.starts_with("160000 "));
        // A split index holds some entries in its shared index: it never
        // stands alone, so it is never read for gitlinks (index_is_plain).
        assert_eq!(index_stands_alone(&bytes, id_len), Some(!split), "case {case}");
        if !split {
            assert_eq!(index_has_gitlink(&bytes, id_len), Some(git_says), "case {case} ({format}, v{version}): {listed}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// ---- the kept answer ----

/// One change to a scratch repository (git dir `gd`), for the kept answer.
#[cfg(test)]
#[cfg(unix)]
fn change(top: &str, other: &str, op: usize, n: usize) {
    let gd = git_in(top, &["rev-parse", "--absolute-git-dir"]);
    let quiet = |args: &[&str]| {
        let _ = std::process::Command::new("git").args(args).current_dir(top).output();
    };
    match op {
        0 => git_in(top, &["config", "filter.f.clean", "evil"]).clear(),
        1 => quiet(&["config", "--unset-all", "filter.f.clean"]),
        2 => {
            std::fs::write(format!("{top}/n{n}"), "x\n").unwrap();
            quiet(&["add", &format!("n{n}")]);
        }
        3 => quiet(&["update-index", "--add", "--cacheinfo", &format!("160000,{},link", "3".repeat(40))]),
        4 => quiet(&["update-index", "--force-remove", "link"]),
        5 => {
            let _ = std::fs::create_dir_all(format!("{gd}/remotes"));
            std::fs::write(format!("{gd}/remotes/r"), "URL: ext::sh -c x\n").unwrap();
        }
        6 => {
            let _ = std::fs::remove_dir_all(format!("{gd}/remotes"));
        }
        7 => {
            std::fs::write(format!("{gd}/inc.cfg"), "[filter \"g\"]\n\tclean = evil\n").unwrap();
            git_in(top, &["config", "include.path", "inc.cfg"]).clear();
        }
        8 => quiet(&["config", "--unset-all", "include.path"]),
        9 => {
            let inc = format!("{gd}/inc.cfg");
            let text = std::fs::read_to_string(&inc).unwrap_or_default();
            let next = if text.contains("clean") { text.replace("clean", "clxan") } else { "[filter \"g\"]\n\tclean = evil\n".into() };
            std::fs::write(inc, next).unwrap();
        }
        10 => quiet(&["update-index", "--split-index"]),
        11 => quiet(&["update-index", "--no-split-index"]),
        12 => {
            // The same length, in place, its modified time set back: only the change time tells.
            let config = format!("{gd}/config");
            let text = std::fs::read_to_string(&config).unwrap();
            let next = if text.contains("\tclean = evil") { text.replacen("\tclean = evil", "\tclxan = evil", 1) } else { text.replacen("\tclxan = evil", "\tclean = evil", 1) };
            let was = std::fs::metadata(&config).unwrap().modified().unwrap();
            std::fs::write(&config, next).unwrap();
            std::fs::File::options().write(true).open(&config).unwrap().set_modified(was).unwrap();
        }
        13 => {
            let dot = format!("{top}/.git");
            if std::fs::metadata(&dot).unwrap().is_dir() {
                std::fs::rename(&dot, format!("{top}/.git-away")).unwrap();
                std::fs::write(&dot, format!("gitdir: {other}/.git\n")).unwrap();
            }
        }
        14 => {
            let dot = format!("{top}/.git");
            if std::fs::metadata(&dot).unwrap().is_file() {
                std::fs::remove_file(&dot).unwrap();
                std::fs::rename(format!("{top}/.git-away"), &dot).unwrap();
            }
        }
        15 => git_in(top, &["config", "core.fsmonitor", "evil-hook"]).clear(),
        _ => quiet(&["config", "--unset-all", "core.fsmonitor"]),
    }
}

#[cfg(test)]
#[cfg(unix)]
#[test]
fn a_kept_answer_is_always_what_a_scan_would_say() {
    // Bound: 16 seeded random runs of 10 changes each from 17 kinds (the
    // repo's config, an include and the file it names, the index, gitlinks,
    // remote files, a split index, a rewrite that only the change time
    // tells, a `.git` swapped for a gitfile to another repo); after each, the
    // kept answer (every file taken as old enough to keep) equals a fresh scan.
    let (dir, root) = scratch("kept-model");
    let other = format!("{root}/other");
    std::fs::create_dir_all(&other).unwrap();
    git_in(&other, &["init", "-q"]);
    git_in(&other, &["config", "filter.o.clean", "evil"]);
    let mut rng = Rng(0xdead_beef_cafe_f00d);
    for run in 0..16 {
        let top = format!("{root}/r{run}");
        std::fs::create_dir_all(&top).unwrap();
        git_in(&top, &["init", "-q"]);
        std::fs::write(format!("{top}/f"), "x\n").unwrap();
        git_in(&top, &["add", "f"]);
        git_in(&top, &["commit", "-qm", "s"]);
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").args(READ_FLAGS).args(args).current_dir(&top).output()?;
            Ok::<_, std::io::Error>(whole(out.status.code().unwrap_or(-1), out.stdout))
        };
        let key = format!("invariants-{run}");
        let mut done = Vec::new();
        for step in 0..10 {
            let op = rng.below(17);
            change(&top, &other, op, step);
            done.push(op);
            let kept = programs_here_at(&key, &top, git, SystemTime::now() + Duration::from_secs(60), &|_| true).unwrap();
            let fresh = repo_programs(git).unwrap();
            assert_eq!(kept, fresh, "run {run}, changes {done:?}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
