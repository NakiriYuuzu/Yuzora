//! Properties of the Files lane's git status: what the fixes to it restored,
//! over generated porcelain output and requests.

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

const XY: [char; 9] = ['M', 'A', 'D', 'R', 'C', 'U', '?', '!', ' '];

/// One record of `git status --porcelain=v1 -z`: its XY, its path (UTF-8 or
/// not), and for a rename or copy the source after it.
fn record() -> impl Strategy<Value = (char, char, Vec<u8>)> {
    (
        prop::sample::select(XY.to_vec()),
        prop::sample::select(XY.to_vec()),
        prop_oneof![
            3 => "[a-z/ \u{fffd}é]{1,8}".prop_map(String::into_bytes),
            1 => "[a-z]{1,4}".prop_map(|p| [p.as_bytes(), b"\xff.rs"].concat()),
        ],
    )
}

proptest! {
    #![proptest_config(config(512))]

    /// a85cf5e1: every mark names a path exactly as git printed it, joined to
    /// the top; a path that is not UTF-8 gets no mark (a stand-in for it, with
    /// U+FFFD, could name another file), and a rename's source is no change.
    #[test]
    fn a_status_marks_only_paths_that_are_utf8_and_each_as_git_named_it(
        records in prop::collection::vec(record(), 0..10),
        limit in 0usize..12,
    ) {
        let mut out = b"## main...origin/main [ahead 1]\0".to_vec();
        let mut want = Vec::new();
        let mut cut = false;
        for (x, y, path) in &records {
            out.extend([*x as u8, *y as u8, b' ']);
            out.extend(path);
            out.push(0);
            if matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C') {
                out.extend(b"source\xff\0");
            }
            let (Some(mark), Ok(path)) = (mark_of(*x, *y), std::str::from_utf8(path)) else {
                continue;
            };
            if want.len() >= limit {
                cut = true;
                break;
            }
            want.push((join("/r", path), mark));
        }
        let status = parse_porcelain("/r", &out, limit);
        prop_assert_eq!(&status.marks, &want);
        prop_assert_eq!(status.truncated, cut);
        prop_assert_eq!((status.branch.as_deref(), status.ahead), (Some("main"), 1));
    }

    /// 6aeb897e: every git call the Files lane makes, here or on a machine,
    /// starts no fsmonitor command and takes no optional lock.
    #[test]
    fn every_git_call_starts_no_fsmonitor_and_takes_no_optional_lock(
        cwd in "/[a-z/ ]{0,12}",
        on in prop::option::of("[a-z]{1,6}"),
        args in prop::collection::vec("[a-z-=.]{1,10}", 0..5),
    ) {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let req = request(&cwd, on.as_deref(), &args);
        prop_assert_eq!(req.program.as_str(), "git");
        let flags = ["--no-optional-locks", "-c", "core.fsmonitor=false"];
        let given: Vec<&str> = req.args.iter().map(String::as_str).collect();
        prop_assert_eq!(given.get(..flags.len()), Some(&flags[..]), "{:?}", given);
        prop_assert_eq!(&given[flags.len()..], &args[..]);
    }
}
