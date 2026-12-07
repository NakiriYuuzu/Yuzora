//! What the Files sidebar's searches cost, with no window. Quick open
//! (`findFiles`): the listing it makes when it has none from the last 15 s,
//! and the match of a query against that listing, as the host function runs
//! them. Contents (`grep` on a machine without ripgrep): the built-in search.
//!
//! ```sh
//! cargo run --release -p yuzora-files --example find_cost -- \
//!   --root /path/to/folder [-n 10] [--queries a,main,mod.rs] [--grep main,TODO] \
//!   [--only list|match|grep]
//! ```
//!
//! A sample is one whole operation: `list` walks the folder (`list_files`,
//! as a search after 15 s does); `match` scores every listed path for one
//! query and keeps the best 200 with their indices (`fuzzy_top`), then turns
//! them into the JSON the host hands the mod; `grep` searches the files'
//! lines for a fixed string, smart case, at most 500 hits (`grep_local`, as
//! the sidebar asks). Each line prints the median and
//! the range in milliseconds, the number of samples, and a digest of the
//! answer, so two builds can be checked to give the same one. To compare
//! builds, run their binaries one after the other, several times over.

use std::hash::{Hash, Hasher};
use std::time::Instant;

use yuzora_files::search;

/// What the sidebar asks for (`limit: 200` in `yuzora-sidebar-files`).
const LIMIT: usize = 200;
/// What the sidebar asks for (`limit: 500`).
const GREP_LIMIT: usize = 500;
/// `LISTING_LIMIT` in `lib.rs`.
const LISTING_LIMIT: usize = 200_000;

fn main() {
    let mut root = String::new();
    let mut runs = 10;
    let mut queries: Vec<String> = [
        "a",
        "m",
        "mo",
        "mod",
        "mod.",
        "mod.r",
        "mod.rs",
        "srclib",
        "Cargo.toml",
        "readme",
    ]
    .map(str::to_owned)
    .to_vec();
    let mut greps: Vec<String> = ["fn main", "zzz-not-there"].map(str::to_owned).to_vec();
    let mut only = None;
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--root" => root = value(),
            "-n" => runs = value().parse().expect("-n takes a number"),
            "--queries" => queries = value().split(',').map(str::to_owned).collect(),
            "--grep" => greps = value().split(',').map(str::to_owned).collect(),
            "--only" => only = Some(value()),
            other => panic!("unknown flag {other}"),
        }
    }
    assert!(!root.is_empty(), "--root is required");
    let ms = |at: Instant| at.elapsed().as_secs_f64() * 1000.;
    if only.as_deref() == Some("grep") {
        for query in &greps {
            let mut times = Vec::new();
            let mut answer = String::new();
            for _ in 0..runs {
                let at = Instant::now();
                let found = search::grep_local(&root, query, false, false, false, GREP_LIMIT)
                    .expect("a search");
                times.push(ms(at));
                answer = format!(
                    "{} {} {} {}",
                    serde_json::json!(found.hits),
                    found.truncated,
                    found.files,
                    found.skipped
                );
            }
            let mut h = std::hash::DefaultHasher::new();
            answer.hash(&mut h);
            report(&format!("grep {query:?}"), times, h.finish());
        }
        return;
    }

    let mut times = Vec::new();
    let mut list = None;
    // `match` alone lists once, for the paths it matches.
    let lists = if only.as_deref() == Some("match") {
        1
    } else {
        runs
    };
    for _ in 0..lists {
        let at = Instant::now();
        let listed = search::list_files(&root, None, false, LISTING_LIMIT).expect("a listing");
        times.push(ms(at));
        list = Some(listed);
    }
    let list = list.expect("listed once");
    let digest = {
        let mut h = std::hash::DefaultHasher::new();
        (&list.files, list.truncated, list.skipped, list.unfiltered).hash(&mut h);
        h.finish()
    };
    println!(
        "{} files (truncated {}, skipped {})",
        list.files.len(),
        list.truncated,
        list.skipped
    );
    if only.as_deref() != Some("match") {
        report("list", times, digest);
    }
    if only.as_deref() == Some("list") {
        return;
    }
    for query in &queries {
        let mut times = Vec::new();
        let mut answer = String::new();
        for _ in 0..runs {
            let at = Instant::now();
            let (matches, more) = search::fuzzy_top(query, &list.files, LIMIT);
            let json = serde_json::json!({ "matches": matches, "more": more });
            times.push(ms(at));
            answer = json.to_string();
        }
        let mut h = std::hash::DefaultHasher::new();
        answer.hash(&mut h);
        report(&format!("match {query:?}"), times, h.finish());
    }
}

fn report(name: &str, mut times: Vec<f64>, digest: u64) {
    times.sort_by(f64::total_cmp);
    println!(
        "{name:24} median {:9.3} ms  range {:9.3} .. {:9.3}  n {:3}  digest {digest:016x}",
        times[times.len() / 2],
        times[0],
        times[times.len() - 1],
        times.len(),
    );
}
