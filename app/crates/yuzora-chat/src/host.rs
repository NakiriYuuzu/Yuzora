//! Where an agent runs, and how the sidecar looks there. Files on this computer
//! are read directly, and its processes asked without starting a program where the
//! system lets (Linux's /proc, Windows' process snapshot and Restart Manager).
//! Another machine (a terminal address like `box/t3`) and, on Windows with WSL, the
//! distribution herdr-core runs in are read through herdr-core: each look is one
//! `machine.exec` of a short `sh` script there (PowerShell on a Windows machine,
//! which has no sh), over one long-lived `hc connect` per machine.

use crate::files;
use crate::hc;
use base64::Engine as _;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A folder entry: its path, when it was last written, whether it is a folder.
pub struct Entry {
    pub path: PathBuf,
    pub modified: SystemTime,
    pub dir: bool,
}

/// What a read of a growing file got: its length, where the bytes start, the bytes.
#[derive(Debug, PartialEq)]
pub struct Chunk {
    pub len: u64,
    pub start: u64,
    pub bytes: Vec<u8>,
}

/// Skills (`<root>/<name>/SKILL.md`) or prompts (`<root>/<name>.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Skill,
    Prompt,
}

/// What finding and following a session needs of the machine the agent runs on.
pub trait Look: Send + Sync {
    /// The files a process has open; empty where that can't be listed (Windows: `held_by` asks
    /// about given files instead).
    fn open_paths(&self, pid: i64) -> Vec<String>;
    /// A process's children.
    fn children(&self, pid: i64) -> Vec<i64>;
    /// The processes below one, nearest first: at most DEPTH generations, MAX_BELOW of them.
    fn descendants(&self, pid: i64) -> Vec<i64> {
        let mut out = Vec::new();
        let mut level = vec![pid];
        for _ in 0..DEPTH {
            let mut next = Vec::new();
            for p in level {
                for c in self.children(p) {
                    if c != pid && !out.contains(&c) && out.len() < MAX_BELOW {
                        out.push(c);
                        next.push(c);
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            level = next;
        }
        out
    }
    /// Of files, those a process in pids has open.
    fn held_by(&self, pids: &[i64], files: &[PathBuf]) -> Vec<PathBuf> {
        let open: Vec<String> = pids.iter().flat_map(|&p| self.open_paths(p)).collect();
        files.iter().filter(|f| open.iter().any(|o| same_path(Path::new(o), f))).cloned().collect()
    }
    /// When a process started, by the clock of the machine it runs on (its files' times go by the
    /// same clock); None where that can't be asked.
    fn process_start(&self, pid: i64) -> Option<SystemTime>;
    /// A folder's real path.
    fn real(&self, dir: &str) -> Option<String>;
    /// A small file's text (up to 1 MiB).
    fn read(&self, path: &Path) -> Option<String>;
    /// A file's first line, as JSON (up to 1 MiB).
    fn first_line(&self, path: &Path) -> Option<Value>;
    /// A folder's entries.
    fn list(&self, dir: &Path) -> Vec<Entry>;
    /// `dir/<each subfolder>/name`, where that is there.
    fn each(&self, dir: &Path, name: &str) -> Vec<Entry>;
    fn modified(&self, path: &Path) -> Option<SystemTime>;
    /// The file from `from` on: from 0 when it got shorter, from its last `tail` bytes
    /// when reading from 0 and it is longer. None when it can't be read.
    fn read_from(&self, path: &Path, from: u64, tail: u64) -> Option<Chunk>;
    /// For each (shape, root): its skills or prompts as (name, the first 8 KiB).
    fn heads(&self, jobs: &[(Shape, PathBuf)]) -> Vec<Vec<(String, String)>>;
    /// Several small files at once.
    fn read_all(&self, paths: &[PathBuf]) -> Vec<Option<String>> {
        paths.iter().map(|p| self.read(p)).collect()
    }
    /// Every file and folder under root that git doesn't ignore, relative, folders with a trailing "/".
    fn index(&self, root: &Path) -> Vec<String>;
}

/// This computer.
pub struct Local;

pub static LOCAL: Local = Local;

impl Look for Local {
    #[cfg(target_os = "linux")]
    fn open_paths(&self, pid: i64) -> Vec<String> {
        let Ok(dir) = std::fs::read_dir(format!("/proc/{pid}/fd")) else { return Vec::new() };
        dir.flatten()
            .filter_map(|e| std::fs::read_link(e.path()).ok())
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    fn open_paths(&self, pid: i64) -> Vec<String> {
        let lsof = if Path::new("/usr/sbin/lsof").exists() { "/usr/sbin/lsof" } else { "lsof" };
        let Ok(out) = std::process::Command::new(lsof).args(["-n", "-P", "-Fn", "-p", &pid.to_string()]).output()
        else {
            return Vec::new();
        };
        String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.strip_prefix('n')).map(str::to_string).collect()
    }

    /// Not listed on Windows: `held_by` asks the Restart Manager about the files instead.
    #[cfg(windows)]
    fn open_paths(&self, _pid: i64) -> Vec<String> {
        Vec::new()
    }

    #[cfg(windows)]
    fn held_by(&self, pids: &[i64], files: &[PathBuf]) -> Vec<PathBuf> {
        files.iter().filter(|f| win::users(f).iter().any(|u| pids.contains(u))).cloned().collect()
    }

    /// From /proc/<pid>/task/*/children; where the kernel keeps none, from every process's stat.
    #[cfg(target_os = "linux")]
    fn children(&self, pid: i64) -> Vec<i64> {
        let Ok(tasks) = std::fs::read_dir(format!("/proc/{pid}/task")) else { return Vec::new() };
        let mut out = Vec::new();
        let mut listed = false;
        for t in tasks.flatten() {
            if let Ok(s) = std::fs::read_to_string(t.path().join("children")) {
                listed = true;
                out.extend(s.split_whitespace().filter_map(|c| c.parse::<i64>().ok()));
            }
        }
        if !listed {
            let Ok(all) = std::fs::read_dir("/proc") else { return Vec::new() };
            for e in all.flatten() {
                let Some(p) = e.file_name().to_str().and_then(|n| n.parse::<i64>().ok()) else { continue };
                let stat = std::fs::read_to_string(e.path().join("stat")).ok();
                if stat.as_deref().and_then(proc_stat).is_some_and(|s| s.ppid == pid) {
                    out.push(p);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    fn children(&self, pid: i64) -> Vec<i64> {
        let Ok(out) = std::process::Command::new("pgrep").args(["-P", &pid.to_string()]).output() else {
            return Vec::new();
        };
        String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.trim().parse().ok()).collect()
    }

    #[cfg(windows)]
    fn children(&self, pid: i64) -> Vec<i64> {
        win::table().into_iter().filter(|&(_, parent)| parent == pid).map(|(p, _)| p).collect()
    }

    /// One snapshot of every process, not one per generation.
    #[cfg(windows)]
    fn descendants(&self, pid: i64) -> Vec<i64> {
        below(&win::table(), pid)
    }

    /// From /proc/<pid>/stat's start (clock ticks after boot) and /proc/stat's boot time.
    #[cfg(target_os = "linux")]
    fn process_start(&self, pid: i64) -> Option<SystemTime> {
        let st = proc_stat(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)?;
        let boot = boot_time(&std::fs::read_to_string("/proc/stat").ok()?)?;
        // SAFETY: sysconf only reads a constant of the system.
        let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        let hz = if hz > 0 { hz as u64 } else { 100 };
        Some(UNIX_EPOCH + Duration::from_secs(boot) + Duration::from_millis(st.start.saturating_mul(1000) / hz))
    }

    /// From ps's elapsed time ([[dd-]hh:]mm:ss).
    #[cfg(all(unix, not(target_os = "linux")))]
    fn process_start(&self, pid: i64) -> Option<SystemTime> {
        let out = std::process::Command::new("ps").args(["-o", "etime=", "-p", &pid.to_string()]).output().ok()?;
        SystemTime::now().checked_sub(parse_etime(String::from_utf8_lossy(&out.stdout).trim())?)
    }

    #[cfg(windows)]
    fn process_start(&self, pid: i64) -> Option<SystemTime> {
        win::started(pid)
    }

    fn real(&self, dir: &str) -> Option<String> {
        let p = std::fs::canonicalize(dir).ok()?;
        Some(plain(p.to_str()?))
    }

    fn read(&self, path: &Path) -> Option<String> {
        use std::io::Read;
        let mut s = String::new();
        std::fs::File::open(path).ok()?.take(1 << 20).read_to_string(&mut s).ok()?;
        Some(s)
    }

    fn first_line(&self, path: &Path) -> Option<Value> {
        crate::chat::first_line(path)
    }

    fn list(&self, dir: &Path) -> Vec<Entry> {
        let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
        rd.flatten()
            .filter_map(|e| {
                let path = e.path();
                let meta = std::fs::metadata(&path).ok()?;
                Some(Entry { modified: meta.modified().ok()?, dir: meta.is_dir(), path })
            })
            .collect()
    }

    fn each(&self, dir: &Path, name: &str) -> Vec<Entry> {
        let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
        rd.flatten()
            .filter_map(|e| {
                let path = e.path().join(name);
                let meta = std::fs::metadata(&path).ok()?;
                Some(Entry { modified: meta.modified().ok()?, dir: meta.is_dir(), path })
            })
            .collect()
    }

    fn modified(&self, path: &Path) -> Option<SystemTime> {
        std::fs::metadata(path).ok()?.modified().ok()
    }

    fn read_from(&self, path: &Path, from: u64, tail: u64) -> Option<Chunk> {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(path).ok()?;
        let len = f.metadata().ok()?.len();
        let start = start_of(len, from, tail);
        let mut bytes = Vec::new();
        if len > start {
            // Room made once: a first read is up to 16 MiB, and every copy of it costs milliseconds.
            bytes.reserve((len - start) as usize);
            f.seek(SeekFrom::Start(start)).ok()?;
            f.read_to_end(&mut bytes).ok()?;
        }
        Some(Chunk { len, start, bytes })
    }

    fn heads(&self, jobs: &[(Shape, PathBuf)]) -> Vec<Vec<(String, String)>> {
        let head = |p: &Path| -> Option<String> {
            let text = std::fs::read_to_string(p).ok()?;
            Some(text.chars().take(8192).collect())
        };
        jobs.iter()
            .map(|(shape, root)| {
                let Ok(dir) = std::fs::read_dir(root) else { return Vec::new() };
                dir.flatten()
                    .filter_map(|e| {
                        let path = e.path();
                        match shape {
                            Shape::Skill => {
                                Some((e.file_name().to_string_lossy().into_owned(), head(&path.join("SKILL.md"))?))
                            }
                            Shape::Prompt => {
                                if path.extension().and_then(|x| x.to_str()) != Some("md") {
                                    return None;
                                }
                                Some((path.file_stem()?.to_str()?.to_string(), head(&path)?))
                            }
                        }
                    })
                    .collect()
            })
            .collect()
    }

    fn index(&self, root: &Path) -> Vec<String> {
        files::index(root).paths
    }
}

/// Where a read starts: `from`, from 0 when the file got shorter, from its last `tail`
/// bytes when reading from 0.
pub fn start_of(len: u64, from: u64, tail: u64) -> u64 {
    let start = if len < from { 0 } else { from };
    if start == 0 && len > tail { len - tail } else { start }
}

/// ([[dd-]hh:]mm:ss) as a duration.
pub fn parse_etime(s: &str) -> Option<Duration> {
    let (days, rest) = match s.split_once('-') {
        Some((d, r)) => (d.parse::<u64>().ok()?, r),
        None => (0, s),
    };
    let mut secs = 0;
    for part in rest.split(':') {
        secs = secs * 60 + part.parse::<u64>().ok()?;
    }
    Some(Duration::from_secs(days * 86_400 + secs))
}

/// How many generations below a process `descendants` looks, and how many processes it gives at most.
pub const DEPTH: usize = 4;
pub const MAX_BELOW: usize = 64;

/// The processes below root in a (pid, parent) table, nearest first: at most DEPTH generations,
/// MAX_BELOW of them. A table with a loop in it (a parent's pid reused) ends.
pub fn below(table: &[(i64, i64)], root: i64) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut level = vec![root];
    for _ in 0..DEPTH {
        let next: Vec<i64> = table
            .iter()
            .filter(|(p, parent)| level.contains(parent) && *p != root && *p != *parent)
            .map(|&(p, _)| p)
            .collect();
        let mut fresh = Vec::new();
        for p in next {
            if !out.contains(&p) && out.len() < MAX_BELOW {
                out.push(p);
                fresh.push(p);
            }
        }
        if fresh.is_empty() {
            break;
        }
        level = fresh;
    }
    out
}

/// "<pid> <parent>" lines (ps -A -o pid= -o ppid=, or PowerShell's process list).
pub fn parse_table(out: &str) -> Vec<(i64, i64)> {
    out.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?.parse().ok()?, w.next()?.parse().ok()?))
        })
        .collect()
}

/// What /proc/<pid>/stat says of a process: its parent and when it started (clock ticks after boot).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, PartialEq)]
pub struct ProcStat {
    pub ppid: i64,
    pub start: u64,
}

/// Reads /proc/<pid>/stat. The name between the parentheses may hold anything, spaces and
/// parentheses too: the fields are counted from its last ")".
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn proc_stat(s: &str) -> Option<ProcStat> {
    let (_, rest) = s.rsplit_once(')')?;
    let f: Vec<&str> = rest.split_whitespace().collect();
    // After the name: state (field 3), ppid (4), …, starttime (22).
    Some(ProcStat { ppid: f.get(1)?.parse().ok()?, start: f.get(19)?.parse().ok()? })
}

/// When the system booted, in seconds since 1970, from /proc/stat's btime line.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn boot_time(s: &str) -> Option<u64> {
    s.lines().find_map(|l| l.strip_prefix("btime ")).and_then(|v| v.trim().parse().ok())
}

/// A Windows FILETIME (100 ns ticks since 1601) as a time; None before 1970.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn filetime(ticks: u64) -> Option<SystemTime> {
    const TO_1970: u64 = 116_444_736_000_000_000;
    let since = ticks.checked_sub(TO_1970)?;
    UNIX_EPOCH.checked_add(Duration::from_secs(since / 10_000_000) + Duration::from_nanos(since % 10_000_000 * 100))
}

/// Whether a path is written the Windows way: a drive ("C:…") or a UNC or `\\?\` path.
pub fn windows_path(s: &str) -> bool {
    s.as_bytes().get(1) == Some(&b':') || s.starts_with(r"\\")
}

/// A path as it compares: a Windows one without `\\?\`, with "\\", in lower case and without a
/// trailing separator, as canonicalize and the file watcher may each write it; another without a
/// trailing "/".
pub fn path_key(p: &Path) -> String {
    let s = p.to_string_lossy();
    if windows_path(&s) {
        let k = plain(&s).replace('/', "\\").to_lowercase();
        let t = k.trim_end_matches('\\');
        if t.len() < k.len() && t.ends_with(':') { format!("{t}\\") } else { t.to_string() }
    } else {
        // "/a/" is "/a"; "/" stays.
        let t = s.trim_end_matches('/');
        if t.is_empty() && !s.is_empty() { "/".into() } else { t.to_string() }
    }
}

/// Whether two paths name the same file (Windows paths in any case and with either slash).
pub fn same_path(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}

/// Whether path is dir or inside it.
pub fn under(path: &Path, dir: &Path) -> bool {
    let (p, d) = (path_key(path), path_key(dir));
    if p == d {
        return true;
    }
    let sep = if windows_path(&d) { '\\' } else { '/' };
    p.strip_prefix(d.as_str()).is_some_and(|rest| d.ends_with(sep) || rest.starts_with(sep))
}

/// A Windows path without the `\\?\` that canonicalize puts in front of it.
pub fn plain(p: &str) -> String {
    if let Some(rest) = p.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        p.strip_prefix(r"\\?\").unwrap_or(p).to_string()
    }
}

/// Whether two folders are the same: Windows paths with either slash and in any case.
pub fn same_dir(a: &str, b: &str) -> bool {
    if windows_path(a) || windows_path(b) {
        let norm = |s: &str| plain(s).replace('/', "\\").trim_end_matches('\\').to_lowercase();
        norm(a) == norm(b)
    } else {
        a == b
    }
}

/// A path on a machine reached through herdr-core: a POSIX path, whatever this computer joins with.
fn posix(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// The most one read of another machine's transcript carries.
const READ_CAP: u64 = 4 << 20;
/// The scripts' common start: which stat this machine has (GNU's -c, BSD's -f), as
/// st, which prints "<mtime> <type>/<name>" for each path given, and mt.
const STAT: &str = r#"export LC_ALL=C
if stat -c %Y . >/dev/null 2>&1; then
  st() { stat -L -c '%Y %F/%n' -- "$@" 2>/dev/null; }
  mt() { stat -L -c '%Y' -- "$1" 2>/dev/null; }
else
  st() { stat -L -f '%m %HT/%N' -- "$@" 2>/dev/null; }
  mt() { stat -L -f '%m' -- "$1" 2>/dev/null; }
fi
"#;
const OPEN_PATHS: &str = r#"p=$1
if [ -d "/proc/$p/fd" ]; then
  for f in /proc/"$p"/fd/*; do readlink "$f"; done 2>/dev/null
else
  l=$(command -v lsof || echo /usr/sbin/lsof)
  "$l" -n -P -Fn -p "$p" 2>/dev/null | sed -n 's/^n//p'
fi
exit 0"#;
const CHILDREN: &str = r#"LC_ALL=C ps -A -o pid= -o ppid= 2>/dev/null | awk -v p="$1" '$2 == p { print $1 }'"#;
/// Every process and its parent, for the processes below one.
const TABLE: &str = r#"LC_ALL=C ps -A -o pid= -o ppid= 2>/dev/null"#;
/// The age, then that machine's time: the start goes by its clock, which may not be this computer's.
const AGE: &str = r#"LC_ALL=C ps -o etime= -p "$1" && date +%s"#;
const REAL: &str = r#"cd -P -- "$1" 2>/dev/null && pwd -P"#;
const READ: &str = r#"[ -f "$1" ] && [ -r "$1" ] || exit 3
head -c 1048576 "$1""#;
const FIRST_LINE: &str = r#"[ -f "$1" ] && [ -r "$1" ] || exit 3
head -c 1048576 "$1" | head -n 1"#;
/// Only what is there: a folder that matches nothing leaves the pattern itself, and a broken
/// link (BSD stat -L tells of the link, GNU's of nothing) is passed over, as here. Once, a broken
/// link first hid everything after it.
const LIST: &str = r#"cd -- "$1" 2>/dev/null || exit 0
set -- *
for f; do shift; [ -e "$f" ] && set -- "$@" "$f"; done
[ "$#" -gt 0 ] || exit 0
st "$@"
exit 0"#;
const EACH: &str = r#"cd -- "$1" 2>/dev/null || exit 0
set -- */"$2"
for f; do shift; [ -e "$f" ] && set -- "$@" "$f"; done
[ "$#" -gt 0 ] || exit 0
st "$@"
exit 0"#;
const MODIFIED: &str = r#"mt "$1""#;
/// "<len> <start>", then the bytes from start, at most cap of them.
const READ_FROM: &str = r#"f=$1; o=$2; cap=$3; tail=$4
[ -f "$f" ] && [ -r "$f" ] || exit 3
n=$(wc -c < "$f" | tr -d ' ')
s=$o
[ "$n" -lt "$o" ] && s=0
[ "$s" -eq 0 ] && [ "$n" -gt "$tail" ] && s=$((n - tail))
printf '%s %s\n' "$n" "$s"
[ "$n" -gt "$s" ] && tail -c +"$((s + 1))" "$f" | head -c "$cap"
exit 0"#;
/// For each (shape, root): a record separator, then each skill or prompt as a group
/// separator, its name, a newline and its first 8 KiB.
const HEADS: &str = r#"while [ $# -ge 2 ]; do
  shape=$1; root=$2; shift 2
  printf '\036\n'
  [ -d "$root" ] || continue
  if [ "$shape" = s ]; then
    for f in "$root"/*/SKILL.md; do
      [ -f "$f" ] || continue
      d=${f%/SKILL.md}; printf '\035%s\n' "${d##*/}"; head -c 8192 "$f"; printf '\n'
    done
  else
    for f in "$root"/*.md; do
      [ -f "$f" ] || continue
      n=${f##*/}; printf '\035%s\n' "${n%.md}"; head -c 8192 "$f"; printf '\n'
    done
  fi
done
exit 0"#;
const READ_ALL: &str = r#"for f; do
  printf '\036'
  if [ -f "$f" ] && [ -r "$f" ]; then printf '1\n'; head -c 1048576 "$f"; else printf '0\n'; fi
done
exit 0"#;
/// The root .gitignore, a record separator, then the paths under the folder, with
/// .git and the folders the root .gitignore names by plain name left out as they are
/// found (the rest of its patterns are applied here).
const INDEX: &str = r#"cd -- "$1" 2>/dev/null || exit 3
max=$2
cat .gitignore 2>/dev/null
printf '\n\036\n'
set -- -name .git
cr=$(printf '\r')
if [ -f .gitignore ]; then
  while IFS= read -r l || [ -n "$l" ]; do
    l=${l%"$cr"}
    case $l in ''|'#'*|'!'*|*[*?[\\]*) continue;; esac
    a=
    case $l in /*) a=1; l=${l#/};; esac
    l=${l%/}
    [ -n "$l" ] || continue
    case $l in */*) a=1;; esac
    if [ -n "$a" ]; then set -- "$@" -o -path "./$l"; else set -- "$@" -o -name "$l"; fi
  done < .gitignore
fi
find . \( -type d \( "$@" \) \) -prune -o -type d -exec sh -c 'for d; do printf "%s/\n" "$d"; done' sh {} + -o -print 2>/dev/null | head -n "$max"
exit 0"#;
/// How many paths another machine's folder lists for "@" at most.
const INDEX_MAX: usize = 50_000;

/// A machine herdr-core reaches: `on` another machine, or None for the core's own
/// (the WSL distribution, when the app runs on Windows).
pub struct Core {
    on: Option<String>,
    hc: hc::Bin,
    conn: Mutex<Option<hc::Conn>>,
    home: Mutex<Option<PathBuf>>,
    /// Whether it is Windows, which has no sh (its scripts run in PowerShell): known after the
    /// first script.
    windows: Mutex<Option<bool>>,
    /// The tests run the scripts on this computer instead, with this shell.
    #[cfg(all(test, unix))]
    here: Option<&'static str>,
}

impl Core {
    pub fn new(hc: hc::Bin, on: Option<String>) -> Core {
        Core {
            on,
            hc,
            conn: Mutex::new(None),
            home: Mutex::new(None),
            windows: Mutex::new(None),
            #[cfg(all(test, unix))]
            here: None,
        }
    }

    /// The machine's name ("" for herdr-core's own).
    pub fn name(&self) -> &str {
        self.on.as_deref().unwrap_or("")
    }

    /// Runs script under `sh` there with args, or, on a Windows machine, ps under PowerShell
    /// (an empty ps: nothing to ask there); its output when it exited 0.
    fn sh(&self, script: &str, ps: &str, args: &[&str], timeout: u32) -> Option<Vec<u8>> {
        let mut argv = vec!["sh", "-c", script, "sh"];
        argv.extend_from_slice(args);
        #[cfg(all(test, unix))]
        if let Some(shell) = self.here {
            argv[0] = shell;
            return tests::run(&argv);
        }
        if !self.windows() {
            match self.exec(&argv, timeout) {
                // As app/src/programs.rs tells a Windows machine.
                Err(e) if e.contains("cannot start sh: program not found") => {
                    *self.windows.lock().unwrap() = Some(true);
                }
                r => {
                    if r.is_ok() {
                        *self.windows.lock().unwrap() = Some(false);
                    }
                    return r.ok().flatten();
                }
            }
        }
        if ps.is_empty() {
            return Some(Vec::new());
        }
        let argv = ps::argv(ps, args);
        self.exec(&argv.iter().map(String::as_str).collect::<Vec<_>>(), timeout).ok().flatten()
    }

    /// Whether it is a Windows machine (as far as known).
    fn windows(&self) -> bool {
        *self.windows.lock().unwrap() == Some(true)
    }

    /// Runs a program there: its output when it exited 0, None when it failed; Err when
    /// herdr-core couldn't run it.
    fn exec(&self, argv: &[&str], timeout: u32) -> Result<Option<Vec<u8>>, String> {
        let r = self.call(json!({"argv": argv, "on": self.on, "timeout": timeout}))?;
        if r["code"].as_i64() != Some(0) {
            return Ok(None);
        }
        Ok(r["stdout"].as_str().and_then(|s| base64::engine::general_purpose::STANDARD.decode(s).ok()))
    }

    fn sh_stat(&self, script: &str, ps: &str, args: &[&str]) -> Option<Vec<u8>> {
        self.sh(&format!("{STAT}{script}"), ps, args, 30)
    }

    fn call(&self, params: Value) -> Result<Value, String> {
        let mut g = self.conn.lock().unwrap();
        for attempt in 0..2 {
            if g.is_none() {
                *g = Some(hc::Conn::open(&self.hc)?);
            }
            match g.as_mut().unwrap().call("machine.exec", params.clone()) {
                Ok(v) => return Ok(v),
                Err(e) if e.starts_with("hc connect") && attempt == 0 => *g = None,
                Err(e) => return Err(e),
            }
        }
        Err("hc connect closed".into())
    }

    /// Its home folder (asked once).
    pub fn home(&self) -> Option<PathBuf> {
        if let Some(h) = self.home.lock().unwrap().clone() {
            return Some(h);
        }
        let out = self.sh(r#"printf '%s' "$HOME""#, ps::HOME, &[], 30)?;
        let h = String::from_utf8(out).ok().filter(|h| h.starts_with('/') || windows_path(h))?;
        let h = PathBuf::from(h);
        *self.home.lock().unwrap() = Some(h.clone());
        Some(h)
    }

    fn text(&self, script: &str, ps: &str, args: &[&str]) -> String {
        self.sh(script, ps, args, 30).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    }

    fn entries(&self, script: &str, ps: &str, args: &[&str], base: &Path) -> Vec<Entry> {
        let out = self.sh_stat(script, ps, args).unwrap_or_default();
        parse_stat(&String::from_utf8_lossy(&out), base)
    }
}

impl Look for Core {
    /// None on a Windows machine.
    fn open_paths(&self, pid: i64) -> Vec<String> {
        self.text(OPEN_PATHS, "", &[&pid.to_string()]).lines().map(str::to_string).collect()
    }

    fn children(&self, pid: i64) -> Vec<i64> {
        let out = self.text(CHILDREN, ps::TABLE, &[&pid.to_string()]);
        if self.windows() {
            return parse_table(&out).into_iter().filter(|&(_, parent)| parent == pid).map(|(p, _)| p).collect();
        }
        out.lines().filter_map(|l| l.trim().parse().ok()).collect()
    }

    /// One look at every process there, not one per generation.
    fn descendants(&self, pid: i64) -> Vec<i64> {
        below(&parse_table(&self.text(TABLE, ps::TABLE, &[])), pid)
    }

    fn process_start(&self, pid: i64) -> Option<SystemTime> {
        let out = self.text(AGE, ps::START, &[&pid.to_string()]);
        if self.windows() {
            return UNIX_EPOCH.checked_add(Duration::from_secs(out.trim().parse().ok()?));
        }
        let mut lines = out.lines();
        let age = parse_etime(lines.next()?.trim())?;
        let now = UNIX_EPOCH + Duration::from_secs(lines.next()?.trim().parse().ok()?);
        now.checked_sub(age)
    }

    fn real(&self, dir: &str) -> Option<String> {
        let r = self.text(REAL, ps::REAL, &[dir]);
        let r = r.trim_end_matches('\n');
        (!r.is_empty()).then(|| r.to_string())
    }

    fn read(&self, path: &Path) -> Option<String> {
        let out = self.sh(READ, ps::READ, &[&posix(path)], 30)?;
        Some(String::from_utf8_lossy(&out).into_owned())
    }

    fn first_line(&self, path: &Path) -> Option<Value> {
        serde_json::from_slice(&self.sh(FIRST_LINE, ps::FIRST_LINE, &[&posix(path)], 30)?).ok()
    }

    fn list(&self, dir: &Path) -> Vec<Entry> {
        self.entries(LIST, ps::LIST, &[&posix(dir)], dir)
    }

    fn each(&self, dir: &Path, name: &str) -> Vec<Entry> {
        self.entries(EACH, ps::EACH, &[&posix(dir), name], dir)
    }

    fn modified(&self, path: &Path) -> Option<SystemTime> {
        let out = self.sh_stat(MODIFIED, ps::MODIFIED, &[&posix(path)])?;
        let secs: u64 = String::from_utf8_lossy(&out).trim().parse().ok()?;
        Some(UNIX_EPOCH + Duration::from_secs(secs))
    }

    /// At most READ_CAP bytes at a time: the caller reads on from where this one ended.
    fn read_from(&self, path: &Path, from: u64, tail: u64) -> Option<Chunk> {
        // PowerShell reads them as 64-bit signed numbers.
        let n = |v: u64| v.min(i64::MAX as u64).to_string();
        let args = [posix(path), n(from), n(READ_CAP), n(tail)];
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        parse_chunk(self.sh(READ_FROM, ps::READ_FROM, &args, 60)?)
    }

    fn heads(&self, jobs: &[(Shape, PathBuf)]) -> Vec<Vec<(String, String)>> {
        let args: Vec<String> = jobs
            .iter()
            .flat_map(|(shape, root)| [if *shape == Shape::Skill { "s" } else { "p" }.to_string(), posix(root)])
            .collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.sh(HEADS, ps::HEADS, &args, 30).unwrap_or_default();
        let mut found = parse_heads(&String::from_utf8_lossy(&out));
        found.resize_with(jobs.len(), Vec::new);
        found
    }

    fn read_all(&self, paths: &[PathBuf]) -> Vec<Option<String>> {
        let args: Vec<String> = paths.iter().map(|p| posix(p)).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.sh(READ_ALL, ps::READ_ALL, &args, 30).unwrap_or_default();
        let mut found = parse_read_all(&String::from_utf8_lossy(&out));
        found.resize(paths.len(), None);
        found
    }

    fn index(&self, root: &Path) -> Vec<String> {
        let out = self.sh(INDEX, ps::INDEX, &[&posix(root), &INDEX_MAX.to_string()], 60).unwrap_or_default();
        parse_index(&String::from_utf8_lossy(&out))
    }
}

/// "<mtime> <type>/<name>" lines (GNU and BSD stat), as entries under base.
fn parse_stat(out: &str, base: &Path) -> Vec<Entry> {
    out.lines()
        .filter_map(|l| {
            let (secs, rest) = l.split_once(' ')?;
            let (kind, name) = rest.split_once('/')?;
            Some(Entry {
                modified: UNIX_EPOCH + Duration::from_secs(secs.parse().ok()?),
                dir: kind.to_lowercase().starts_with("directory"),
                path: base.join(name),
            })
        })
        .collect()
}

/// READ_FROM's answer.
fn parse_chunk(mut out: Vec<u8>) -> Option<Chunk> {
    let nl = memchr::memchr(b'\n', &out)?;
    let head = std::str::from_utf8(&out[..nl]).ok()?;
    let (len, start) = head.split_once(' ')?;
    let (len, start) = (len.parse().ok()?, start.parse().ok()?);
    out.drain(..=nl);
    Some(Chunk { len, start, bytes: out })
}

fn parse_heads(out: &str) -> Vec<Vec<(String, String)>> {
    out.split("\u{1e}\n")
        .skip(1)
        .map(|job| {
            job.split('\u{1d}')
                .skip(1)
                .filter_map(|item| {
                    let (name, text) = item.split_once('\n')?;
                    Some((name.to_string(), text.strip_suffix('\n').unwrap_or(text).to_string()))
                })
                .collect()
        })
        .collect()
}

fn parse_read_all(out: &str) -> Vec<Option<String>> {
    out.split('\u{1e}').skip(1).map(|f| f.strip_prefix("1\n").map(str::to_string)).collect()
}

/// INDEX's answer: the paths the root .gitignore doesn't ignore.
fn parse_index(out: &str) -> Vec<String> {
    let Some((ignore, list)) = out.split_once("\n\u{1e}\n") else { return Vec::new() };
    let mut b = ignore::gitignore::GitignoreBuilder::new("/");
    for line in ignore.lines() {
        let _ = b.add_line(None, line);
    }
    let gi = b.build().ok();
    list.lines()
        .filter_map(|l| l.strip_prefix("./"))
        .filter(|rel| !rel.is_empty() && *rel != "/")
        .filter(|rel| {
            let dir = rel.ends_with('/');
            gi.as_ref().is_none_or(|g| !g.matched_path_or_any_parents(rel.trim_end_matches('/'), dir).is_ignore())
        })
        .map(str::to_string)
        .collect()
}

mod ps;
#[cfg(windows)]
mod win;

#[cfg(test)]
mod parse_tests;
#[cfg(all(test, unix))]
pub(crate) mod tests;
