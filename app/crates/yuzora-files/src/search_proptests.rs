//! Properties of the file list and the search: what the fixes to them
//! restored, over generated listings, ripgrep answers and queries.
#![cfg(unix)]

use std::collections::HashSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use base64::Engine as _;
use serde_json::json;
use yuzora_core::remote::ExecOutput;

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// A path a listing tool prints: parts that may be hidden, `.git`, or not UTF-8.
fn listed_path() -> impl Strategy<Value = Vec<u8>> {
    (
        any::<bool>(),
        prop::collection::vec(
            prop_oneof![
                4 => "[a-z]{1,3}".prop_map(String::into_bytes),
                1 => "\\.[a-z]{1,2}".prop_map(String::into_bytes),
                1 => Just(b".git".to_vec()),
                1 => "[a-z]{1,2}".prop_map(|p| [p.as_bytes(), b"\xff"].concat()),
                1 => "[a-z]{1,2}".prop_map(|p| [p.as_bytes(), "\u{fffd}".as_bytes()].concat()),
            ],
            1..4,
        ),
    )
        .prop_map(|(dot, parts)| {
            let mut path = if dot { b"./".to_vec() } else { Vec::new() };
            path.extend(parts.join(&b'/'));
            path
        })
}

fn shown(path: &[u8], hidden: bool) -> bool {
    let p = String::from_utf8_lossy(path);
    let p = p.strip_prefix("./").unwrap_or(&p);
    p.split('/').all(|part| part != ".git" && (hidden || !part.starts_with('.')))
}

/// What a tool printed: its name, the paths, and for git the deleted ones.
fn printed(tool: &str, listed: &[Vec<u8>], gone: &[Vec<u8>]) -> Vec<u8> {
    let mut out = format!("{tool}\0").into_bytes();
    for p in listed {
        out.extend(p);
        out.push(0);
    }
    if tool == "git" {
        out.push(0);
        for p in gone {
            out.extend(p);
            out.push(0);
        }
    }
    out
}

/// Whether the query character at `i` matches `c` as fuzzy_match has it.
fn same(q: &[char], i: usize, c: char) -> bool {
    if q[i].is_uppercase() { c == q[i] } else { fold(c) == fold(q[i]) }
}

fn subsequence(q: &[char], c: &[char]) -> bool {
    let mut next = 0;
    for &ch in c {
        if next < q.len() && same(q, next, ch) {
            next += 1;
        }
    }
    next == q.len()
}

proptest! {
    #![proptest_config(config(256))]

    /// b4357f55, cf4cf045, d81c8ca3: a file list from another machine names
    /// only paths that can be opened as they are: a path that is not UTF-8 is
    /// left out (a stand-in with U+FFFD could name another file) and the list
    /// said to be incomplete; git's deleted files, `.git` and, unless asked
    /// for, hidden files are left out; it is sorted and cut at the limit.
    #[test]
    fn a_file_list_names_only_paths_that_can_be_opened_as_they_are(
        tool in prop::sample::select(vec!["git", "rg", "find"]),
        listed in prop::collection::vec(listed_path(), 0..10),
        gone in prop::collection::vec(any::<prop::sample::Index>(), 0..3),
        hidden in any::<bool>(),
        limit in 0usize..8,
    ) {
        let gone: Vec<Vec<u8>> = if listed.is_empty() {
            Vec::new()
        } else {
            gone.iter().map(|i| i.get(&listed).clone()).collect()
        };
        let deleted: HashSet<&[u8]> = if tool == "git" {
            gone.iter().map(Vec::as_slice).collect()
        } else {
            HashSet::new()
        };
        let kept: Vec<&Vec<u8>> = listed
            .iter()
            .filter(|p| !deleted.contains(p.as_slice()) && shown(p, hidden))
            .collect();
        let mut want: Vec<String> = kept
            .iter()
            .filter_map(|p| std::str::from_utf8(p).ok())
            .map(|p| p.strip_prefix("./").unwrap_or(p).to_owned())
            .collect();
        want.sort();
        let more = want.len() > limit;
        want.truncate(limit);
        let list = parse_file_list(&printed(tool, &listed, &gone), hidden, limit);
        prop_assert_eq!(&list.files, &want);
        prop_assert_eq!(list.truncated, more);
        prop_assert_eq!(list.skipped, kept.iter().any(|p| std::str::from_utf8(p).is_err()));
        prop_assert_eq!(list.unfiltered, tool == "find");
    }

    /// e95635c2: a listing tool that failed (git or find not 0, rg past 1)
    /// marks the list incomplete, even when it printed no path yet (an
    /// unreadable folder first); with nothing listed and no "no files" answer
    /// it is an error.
    #[test]
    fn a_listing_tool_that_failed_marks_the_list_incomplete_even_when_it_listed_nothing(
        tool in prop::sample::select(vec!["git", "rg", "find"]),
        code in prop::sample::select(vec![0, 1, 2, 3, 128]),
        listed in prop::collection::vec("[a-z]{1,4}(/[a-z]{1,4})?", 0..4),
    ) {
        let listed: Vec<Vec<u8>> = listed.into_iter().map(String::into_bytes).collect();
        let out = ExecOutput {
            code,
            stdout: printed(tool, &listed, &[]),
            stderr: b"cannot read ./shut".to_vec(),
        };
        let failed = if tool == "rg" { code > 1 } else { code != 0 };
        let nothing = listed.is_empty() && tool != "git";
        match read_listing(&out, false, 100) {
            Ok(list) => prop_assert_eq!(list.skipped, failed),
            Err(_) => prop_assert!(nothing && !matches!(code, 0 | 1)),
        }
    }

    /// 0352b702, 8ae9713f, 1ca031d7, 7ff3e2c6: a ripgrep hit goes where its
    /// first match starts, even an empty one (`$`), counted in characters of
    /// the line as shown (bytes that are not UTF-8 each one U+FFFD); only
    /// matches that start in the 300 characters shown are marked, empty ones
    /// not at all; a path that is not UTF-8 is left out and said to be.
    #[test]
    fn a_hit_goes_where_its_first_match_starts_and_marks_only_the_text_shown(
        events in prop::collection::vec(
            (
                prop_oneof![
                    "[a-zé中 ]{0,40}".prop_map(String::into_bytes),
                    prop::collection::vec(any::<u8>(), 0..40),
                    "[a-z]{280,320}".prop_map(String::into_bytes),
                ],
                prop::collection::vec((any::<prop::sample::Index>(), 0usize..4), 1..6),
                any::<bool>(),
            ),
            1..5,
        ),
        limit in 1usize..6,
    ) {
        let mut out = String::new();
        let mut want = Vec::new();
        let mut skipped = false;
        for (n, (raw, subs, path_utf8)) in events.iter().enumerate() {
            let mut starts: Vec<usize> = subs.iter().map(|(i, _)| i.index(raw.len() + 1)).collect();
            starts.sort_unstable();
            let subs: Vec<(usize, usize)> = starts
                .iter()
                .zip(subs)
                .map(|(&s, (_, len))| (s, (s + len).min(raw.len())))
                .collect();
            let lines = match std::str::from_utf8(raw) {
                Ok(text) => json!({"text": text}),
                Err(_) => json!({"bytes": base64::engine::general_purpose::STANDARD.encode(raw)}),
            };
            let path = if *path_utf8 {
                json!({"text": format!("./f{n}.txt")})
            } else {
                json!({"bytes": "Zv8="})
            };
            let submatches: Vec<_> = subs
                .iter()
                .map(|(s, e)| json!({"match": {"text": ""}, "start": s, "end": e}))
                .collect();
            let event = json!({"type": "match", "data": {
                "path": path, "lines": lines, "line_number": n + 1, "submatches": submatches,
            }});
            out.push_str(&event.to_string());
            out.push('\n');
            if !path_utf8 {
                skipped = true;
                continue;
            }
            // rg's line ends with its line break, which is not shown.
            let end = raw.len() - raw.iter().rev().take_while(|b| matches!(b, b'\n' | b'\r')).count();
            let chars = |b: usize| String::from_utf8_lossy(&raw[..b.min(end)]).chars().count();
            let ranges: Vec<(usize, usize)> = subs
                .iter()
                .map(|&(s, e)| (chars(s), chars(e).min(TEXT_CHARS)))
                .filter(|&(s, e)| s < TEXT_CHARS && e > s)
                .collect();
            want.push((n as u64 + 1, chars(subs[0].0) as u64 + 1, ranges));
        }
        let got = parse_rg_json("/r", &out, limit);
        let hits: Vec<_> = got.hits.iter().map(|h| (h.line, h.column, h.ranges.clone())).collect();
        want.truncate(limit);
        prop_assert_eq!(hits, want);
        for h in &got.hits {
            prop_assert!(h.text.chars().count() <= TEXT_CHARS);
            prop_assert!(h.ranges.iter().all(|&(s, e)| s < e && e <= h.text.chars().count()));
        }
        prop_assert!(got.skipped || !skipped || got.truncated);
    }

    /// f799a371: a relative path is named only when every part of it is
    /// UTF-8, and then as its parts with `/` between them.
    #[test]
    fn a_relative_path_is_named_only_when_every_part_is_utf8(
        parts in prop::collection::vec(prop_oneof![
            "[a-z .]{1,4}".prop_map(String::into_bytes),
            prop::collection::vec(1u8..=255, 1..4).prop_filter("one part", |p| !p.contains(&b'/')),
        ], 1..4),
    ) {
        prop_assume!(parts.iter().all(|p| p != b"." && p != b".." && !p.iter().all(|&b| b == b'.')));
        let joined = parts.join(&b'/');
        let rel = Path::new(OsStr::from_bytes(&joined));
        let components: Vec<&[u8]> = rel.components().map(|c| c.as_os_str().as_bytes()).collect();
        let want = components
            .iter()
            .map(|c| std::str::from_utf8(c).ok())
            .collect::<Option<Vec<_>>>()
            .map(|c| c.join("/"));
        prop_assert_eq!(utf8_path(rel), want.clone());
        if let Some(name) = want {
            prop_assert!(
                !name.contains('\u{fffd}') || joined.windows(3).any(|w| w == "\u{fffd}".as_bytes()),
                "{}", name
            );
        }
    }

    /// 5df6bb0c (S4): a query of more than 256 characters (whitespace not
    /// counted) matches nothing, whatever the paths; one within the limit
    /// still finds itself.
    #[test]
    fn a_query_past_the_length_limit_matches_nothing(
        len in 250usize..262,
        spaces in prop::collection::vec(any::<prop::sample::Index>(), 0..4),
    ) {
        let mut query: Vec<char> = (0..len).map(|i| char::from(b'a' + (i % 26) as u8)).collect();
        for at in &spaces {
            query.insert(at.index(query.len() + 1), ' ');
        }
        let query: String = query.into_iter().collect();
        let path: String = query.chars().filter(|c| !c.is_whitespace()).collect();
        let hits = fuzzy_filter(&query, &[path.clone(), format!("x/{path}")], 10);
        prop_assert_eq!(query_too_long(&query), len > MAX_QUERY_CHARS);
        prop_assert_eq!(hits.is_empty(), len > MAX_QUERY_CHARS);
    }

    /// 556b8cc2: the name search says there are more exactly when more paths
    /// matched than it shows.
    #[test]
    fn the_name_search_says_there_are_more_exactly_when_more_matched(
        query in "[a-cA-C]{0,3}",
        paths in prop::collection::vec("[a-cA-C/]{0,8}", 0..12),
        limit in 0usize..6,
    ) {
        let matched = if query_too_long(&query) {
            0
        } else if query.trim().is_empty() {
            paths.len()
        } else {
            paths.iter().filter(|p| fuzzy_match(&query, p).is_some()).count()
        };
        let (hits, more) = fuzzy_top(&query, &paths, limit);
        prop_assert_eq!(hits.len(), matched.min(limit));
        prop_assert_eq!(more, matched > limit);
    }
}

proptest! {
    #![proptest_config(config(64))]

    /// 0a02172b: a fuzzy match is the query as a subsequence of the path, its
    /// indices rising and each on a character the query's matches, also past
    /// the cell cap, where it settles for the leftmost one.
    #[test]
    fn a_fuzzy_match_is_a_subsequence_also_past_the_cell_cap(
        query in "[a-dA-D_/ ]{1,6}",
        path in "[a-dA-D_/]{0,24}",
        long in any::<bool>(),
    ) {
        let (query, path) = if long {
            (query.repeat(20), path.repeat(800))
        } else {
            (query, path)
        };
        let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).collect();
        let c: Vec<char> = path.chars().collect();
        let found = fuzzy_match(&query, &path);
        prop_assert_eq!(found.is_some(), q.is_empty() || subsequence(&q, &c));
        if let Some((_, indices)) = found {
            prop_assert_eq!(indices.len(), q.len());
            prop_assert!(indices.windows(2).all(|w| w[0] < w[1]));
            for (i, &at) in indices.iter().enumerate() {
                prop_assert!(at < c.len() && same(&q, i, c[at]), "{} at {}", i, at);
            }
        }
    }

    /// 04fec8ba: the built-in search takes a file only when it holds no more
    /// than its cap, reading one byte past the cap at most, and then whole.
    #[test]
    fn a_file_is_searched_only_when_it_fits_the_cap_and_then_whole(
        bytes in prop::collection::vec(any::<u8>(), 0..64),
        cap in 0u64..64,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        std::fs::write(&path, &bytes).unwrap();
        let read = read_at_most(&path, cap).unwrap();
        prop_assert_eq!(read, (bytes.len() as u64 <= cap).then_some(bytes));
    }
}
