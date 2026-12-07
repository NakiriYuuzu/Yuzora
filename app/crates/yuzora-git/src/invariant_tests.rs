//! Invariants of yuzora-git's pure models (docs/beta2/research/invariants-models.md,
//! "git"): line diffs, three-way merge chunks, the word-level auto merge,
//! --name-status parsing, the commit sort, hex and the LRU cache.

use crate::diff::{self, Change};
use crate::graph::{RawCommit, topo_sort};
use crate::log::{hex, parse_name_status, to_hex};
use crate::lru::Lru;
use crate::merge::{Chunk, Kind, auto_resolve, merge3};
use proptest::prelude::*;
use serde_json::{Value, json};

/// Every sequence of up to \`max\` items over \`0..alphabet\`.
fn seqs(max: usize, alphabet: u32) -> Vec<Vec<u32>> {
    let mut all = vec![vec![]];
    let mut layer: Vec<Vec<u32>> = vec![vec![]];
    for _ in 0..max {
        layer = layer.iter().flat_map(|s| (0..alphabet).map(move |x| [s.as_slice(), &[x]].concat())).collect();
        all.extend(layer.iter().cloned());
    }
    all
}

fn lcs(a: &[u32], b: &[u32]) -> usize {
    let mut t = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            t[i][j] = if a[i] == b[j] { t[i + 1][j + 1] + 1 } else { t[i + 1][j].max(t[i][j + 1]) };
        }
    }
    t[0][0]
}

/// A change list is an edit script from a to b: changes in order, never
/// touching, never empty, the same lines between them. Returns its edits.
fn check_script(a: &[u32], b: &[u32], cs: &[Change]) -> usize {
    let (mut i, mut j, mut edits) = (0, 0, 0);
    for (k, c) in cs.iter().enumerate() {
        assert!(c.a.start >= i && c.b.start >= j && c.a.start - i == c.b.start - j, "{a:?} {b:?} {cs:?}");
        assert_eq!(a[i..c.a.start], b[j..c.b.start], "{a:?} {b:?} {cs:?}");
        assert!(!c.a.is_empty() || !c.b.is_empty(), "{a:?} {b:?} {cs:?}");
        assert!(k == 0 || c.a.start > i || c.b.start > j, "touching changes are one: {a:?} {b:?} {cs:?}");
        edits += c.a.len() + c.b.len();
        (i, j) = (c.a.end, c.b.end);
    }
    assert_eq!(a[i..], b[j..], "{a:?} {b:?} {cs:?}");
    edits
}

/// Bounded proof: every pair of sequences of up to 4 lines over 3 distinct
/// lines (121 x 121 = 14,641 pairs). Myers finishes within its budget with
/// a minimal edit script (n + m - 2 LCS edits); patience, its fallback past
/// the budget, gives a valid one.
#[test]
fn line_diffs_are_edit_scripts_exhaustively() {
    let all = seqs(4, 3);
    assert_eq!(all.len(), 121);
    for a in &all {
        for b in &all {
            let cs = diff::myers(a, b, diff::budget(a.len(), b.len())).expect("within the budget");
            assert_eq!(check_script(a, b, &cs), a.len() + b.len() - 2 * lcs(a, b), "minimal: {a:?} {b:?} {cs:?}");
            check_script(a, b, &diff::patience(a, b));
        }
    }
}

/// Merged without conflicts: what "apply non-conflicting" plus nothing else writes.
fn apply(chunks: &[Chunk], base: &[u32], ours: &[u32], theirs: &[u32]) -> Option<Vec<u32>> {
    let mut out = Vec::new();
    for c in chunks {
        match c.kind {
            Kind::Conflict => return None,
            Kind::Equal => out.extend(&base[c.base.clone()]),
            Kind::Theirs => out.extend(&theirs[c.theirs.clone()]),
            Kind::Ours | Kind::Same => out.extend(&ours[c.ours.clone()]),
        }
    }
    Some(out)
}

fn swapped(chunks: &[Chunk]) -> Vec<Chunk> {
    chunks
        .iter()
        .map(|c| Chunk {
            kind: match c.kind {
                Kind::Ours => Kind::Theirs,
                Kind::Theirs => Kind::Ours,
                ref k => k.clone(),
            },
            base: c.base.clone(),
            ours: c.theirs.clone(),
            theirs: c.ours.clone(),
        })
        .collect()
}

/// Bounded proof over every base, ours and theirs of up to 3 lines over 3
/// distinct lines (40^3 = 64,000 triples): the chunks cover all three
/// files in order with no empty chunk; each kind says what its lines are
/// (equal: all three the same; ours: theirs is the base and ours is not;
/// theirs: the other way; same: ours is theirs; conflict: they differ);
/// swapping the sides swaps ours and theirs and nothing else; and a side
/// that didn't change, or two sides that changed alike, merge to the other.
#[test]
fn merge_chunks_are_diff3_exhaustively() {
    let all = seqs(3, 3);
    assert_eq!(all.len(), 40);
    let mut triples = 0;
    for base in &all {
        for ours in &all {
            for theirs in &all {
                let chunks = merge3(base, ours, theirs);
                let (mut b, mut o, mut t) = (0, 0, 0);
                for c in &chunks {
                    assert_eq!((c.base.start, c.ours.start, c.theirs.start), (b, o, t), "{base:?} {ours:?} {theirs:?} {chunks:?}");
                    assert!(!(c.base.is_empty() && c.ours.is_empty() && c.theirs.is_empty()), "an empty chunk: {chunks:?}");
                    let (bl, ol, tl) = (&base[c.base.clone()], &ours[c.ours.clone()], &theirs[c.theirs.clone()]);
                    let holds = match c.kind {
                        Kind::Equal => bl == ol && ol == tl,
                        Kind::Ours => tl == bl && ol != bl,
                        Kind::Theirs => ol == bl && tl != bl,
                        Kind::Same => ol == tl,
                        Kind::Conflict => ol != tl,
                    };
                    assert!(holds, "{c:?} of {base:?} {ours:?} {theirs:?}");
                    (b, o, t) = (c.base.end, c.ours.end, c.theirs.end);
                }
                assert_eq!((b, o, t), (base.len(), ours.len(), theirs.len()), "{base:?} {ours:?} {theirs:?} {chunks:?}");
                assert_eq!(merge3(base, theirs, ours), swapped(&chunks), "{base:?} {ours:?} {theirs:?}");
                triples += 1;
            }
            assert_eq!(apply(&merge3(base, base, ours), base, base, ours).as_ref(), Some(ours));
            assert_eq!(apply(&merge3(base, ours, base), base, ours, base).as_ref(), Some(ours));
            assert_eq!(apply(&merge3(base, ours, ours), base, ours, ours).as_ref(), Some(ours));
        }
    }
    assert_eq!(triples, 64_000);
}

/// One line of a --name-status -z listing, and what parse_name_status should read.
fn entry() -> impl Strategy<Value = (String, Value)> {
    let path = "[a-zé .]{1,5}";
    prop_oneof![
        ("[ADMTUX]", path).prop_map(|(k, p)| (format!("{k}\0{p}\0"), json!({ "kind": k, "path": p }))),
        ("[RC]", 0..=100u8, path, path).prop_map(|(k, s, o, n)| (format!("{k}{s:03}\0{o}\0{n}\0"), json!({ "kind": k, "path": n, "orig": o }))),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    /// A side that didn't change, or two that changed alike, merge to the
    /// other, word by word.
    #[test]
    fn auto_resolve_takes_the_only_change(b in "[ab ,é]{0,8}", x in "[ab ,é]{0,8}") {
        prop_assert_eq!(auto_resolve(&b, &b, &x), Some(x.clone()));
        prop_assert_eq!(auto_resolve(&b, &x, &b), Some(x.clone()));
        prop_assert_eq!(auto_resolve(&b, &x, &x), Some(x.clone()));
    }

    /// What git lists is what is read: every entry, in order, after the
    /// newline that ends a log record.
    #[test]
    fn name_status_reads_every_entry(entries in prop::collection::vec(entry(), 0..5), newline in any::<bool>()) {
        let text: String = (if newline { "\n" } else { "" }).to_owned() + &entries.iter().map(|(t, _)| t.as_str()).collect::<String>();
        prop_assert_eq!(parse_name_status(&text), entries.into_iter().map(|(_, v)| v).collect::<Vec<_>>());
    }

    /// Children before parents; among the commits whose children are all
    /// placed, the newest first, then the earliest listed. Up to 8 commits
    /// with parents among the older ones (some not listed).
    #[test]
    fn topo_sort_places_children_first(raw in prop::collection::vec((0..4i64, prop::collection::vec(0..10usize, 0..3)), 0..8), shuffle in any::<u64>()) {
        let n = raw.len();
        let mut commits: Vec<RawCommit> = raw
            .iter()
            .enumerate()
            .map(|(i, (time, ps))| RawCommit { hash: vec![i as u8], parents: ps.iter().filter(|p| **p > i).map(|p| vec![*p as u8]).collect(), time: *time })
            .collect();
        let mut s = shuffle | 1;
        for i in (1..commits.len()).rev() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            commits.swap(i, (s % (i as u64 + 1)) as usize);
        }
        let listed: Vec<Vec<u8>> = commits.iter().map(|c| c.hash.clone()).collect();
        let sorted = topo_sort(commits.clone());
        // The reference: pick the newest ready commit, earliest listed first.
        let mut placed: Vec<Vec<u8>> = Vec::new();
        while placed.len() < n {
            let ready = commits.iter().enumerate().filter(|(_, c)| !placed.contains(&c.hash) && commits.iter().all(|d| placed.contains(&d.hash) || !d.parents.contains(&c.hash)));
            let (_, pick) = ready.max_by_key(|(i, c)| (c.time, std::cmp::Reverse(*i))).expect("no cycles");
            placed.push(pick.hash.clone());
        }
        prop_assert_eq!(sorted.iter().map(|c| c.hash.clone()).collect::<Vec<_>>(), placed);
        prop_assert_eq!(sorted.len(), listed.len());
    }

    /// The cache against a recency list: after every step it holds exactly
    /// the model's entries (probed least recent first, which keeps their
    /// order); a full cache drops its least recently used eighth (at least
    /// one), so it never holds more than its capacity.
    #[test]
    fn lru_keeps_the_most_recently_used(cap in 1..10usize, ops in prop::collection::vec((any::<bool>(), 0..12u8, any::<u8>()), 0..60)) {
        let mut lru = Lru::new(cap);
        let mut model: Vec<(u8, u8)> = Vec::new(); // least recent first
        for (put, k, v) in ops {
            if put {
                if let Some(i) = model.iter().position(|(m, _)| *m == k) {
                    model.remove(i);
                } else if model.len() >= cap {
                    model.drain(..model.len() / 8 + 1);
                }
                model.push((k, v));
                lru.put(k, v);
            } else {
                let want = model.iter().position(|(m, _)| *m == k).map(|i| {
                    let e = model.remove(i);
                    model.push(e);
                    e.1
                });
                prop_assert_eq!(lru.get(&k), want);
            }
            prop_assert!(model.len() <= cap);
            for (k, v) in &model {
                prop_assert_eq!(lru.get(k), Some(*v));
            }
            for k in (0..12u8).filter(|k| !model.iter().any(|(m, _)| m == k)) {
                prop_assert_eq!(lru.get(&k), None);
            }
        }
    }
}

/// Bounded proof: hex reads back every byte pair to_hex writes, upper case
/// too (65,536 pairs).
#[test]
fn hex_round_trips_exhaustively() {
    for x in 0..=u16::MAX {
        let b = x.to_be_bytes();
        assert_eq!(hex(&to_hex(&b)), b);
        assert_eq!(hex(&to_hex(&b).to_uppercase()), b);
    }
}

/// Counterexample: a file whose name starts with a newline loses it: git
/// writes \`M\\0\\nx\\0\` for "\\nx" and parse_name_status reads "x" (it trims
/// newlines off every token, meant for the one that ends a log record).
#[test]
#[ignore = "counterexample: parse_name_status drops leading newlines from file names"]
fn a_name_starting_with_a_newline_reads_back() {
    assert_eq!(parse_name_status("M\0\nx\0"), vec![json!({ "kind": "M", "path": "\nx" })]);
}
