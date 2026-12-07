//! Properties of saving a file on another machine: what the fixes to it
//! restored, over generated answers, names, modes and bytes. The script runs
//! here through `sh`, as the tests do with `on: None`.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use crate::fsops::{Seen, content_hash};

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// `cksum`'s CRC as POSIX defines it, a bit at a time.
fn cksum(bytes: &[u8]) -> u32 {
    let mut crc = 0u32;
    let mut feed = |b: u8| {
        for i in (0..8).rev() {
            let top = (crc >> 31) ^ u32::from((b >> i) & 1);
            crc <<= 1;
            if top == 1 {
                crc ^= 0x04c1_1db7;
            }
        }
    };
    bytes.iter().for_each(|&b| feed(b));
    let mut len = bytes.len() as u64;
    while len != 0 {
        feed((len & 0xff) as u8);
        len >>= 8;
    }
    !crc
}

/// The file as a read of it on a machine leaves it: whole seconds.
fn seen_there(path: &Path) -> Seen {
    let bytes = std::fs::read(path).unwrap();
    let meta = std::fs::metadata(path).unwrap();
    let secs = meta.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    Seen {
        stamp: Stamp {
            len: meta.len(),
            mtime_ms: secs as i64 * 1000,
        },
        hash: content_hash(&bytes),
        crc: posix_crc(&bytes),
    }
}

/// A file name the person may give: spaces, quotes, dollars, dashes, a
/// newline, globs, letters of any script.
fn name() -> impl Strategy<Value = String> {
    "[-a-zA-Z0-9 '\"$`*?\\\\\n;&|<>()é中.]{1,12}"
        .prop_filter("a name", |n| n != "." && n != ".." && !n.starts_with(".yuzora-save-"))
}

/// A line the script may print, and what it says.
#[derive(Clone, Debug)]
enum Said {
    Saved(u64, i64),
    Conflict(u64, i64),
    Gone,
    Refused(&'static str, Refusal),
    Short(u64),
}

impl Said {
    fn line(&self) -> String {
        match self {
            Said::Saved(len, secs) => format!("saved {len} {secs}"),
            Said::Conflict(len, secs) => format!("conflict {len} {secs}"),
            Said::Gone => "conflict gone".to_owned(),
            Said::Refused(word, _) => format!("refused {word}"),
            Said::Short(n) => format!("refused stdin {n}"),
        }
    }

    fn verdict(&self) -> Verdict {
        let stamp = |len: u64, secs: i64| Stamp { len, mtime_ms: secs * 1000 };
        match self.clone() {
            Said::Saved(len, secs) => Verdict::Saved(stamp(len, secs)),
            Said::Conflict(len, secs) => Verdict::Conflict(Some(stamp(len, secs))),
            Said::Gone => Verdict::Conflict(None),
            Said::Refused(_, why) => Verdict::Refused(why),
            Said::Short(n) => Verdict::Short(n),
        }
    }
}

fn said() -> impl Strategy<Value = Said> {
    let stamp = (any::<u64>(), -(1i64 << 40)..(1i64 << 40));
    prop_oneof![
        stamp.clone().prop_map(|(len, secs)| Said::Saved(len, secs)),
        stamp.prop_map(|(len, secs)| Said::Conflict(len, secs)),
        Just(Said::Gone),
        prop::sample::select(vec![
            ("file", Refusal::FileNotWritable),
            ("folder", Refusal::FolderNotWritable),
            ("owner", Refusal::OtherOwner),
            ("group", Refusal::OtherGroup),
            ("acl", Refusal::AccessRules),
            ("notfile", Refusal::NotAFile),
        ])
        .prop_map(|(word, why)| Said::Refused(word, why)),
        any::<u64>().prop_map(Said::Short),
    ]
}

proptest! {
    #![proptest_config(config(512))]

    /// f8908556, 51aeb0f1: only one whole line of a known shape is an answer:
    /// the line without its end, one with more after it, before it or in it,
    /// is none (the file may or may not have been saved).
    #[test]
    fn only_one_whole_line_of_a_known_shape_is_an_answer(
        said in said(),
        junk in "[a-z0-9 ]{1,6}",
    ) {
        let (line, verdict) = (said.line(), said.verdict());
        prop_assert_eq!(parse_verdict(format!("{line}\n").as_bytes()), Some(verdict));
        prop_assert_eq!(parse_verdict(line.as_bytes()), None);
        prop_assert_eq!(parse_verdict(format!("{line} {junk}\n").as_bytes()), None);
        prop_assert_eq!(parse_verdict(format!("{line}\n{junk}\n").as_bytes()), None);
        prop_assert_eq!(parse_verdict(format!("{junk}\n{line}\n").as_bytes()), None);
    }

    /// f8908556: the checksum a save is held to on a machine is the one its
    /// `cksum` prints, for any bytes.
    #[test]
    fn the_checksum_is_the_one_cksum_computes_for_any_bytes(
        bytes in prop::collection::vec(any::<u8>(), 0..600),
    ) {
        prop_assert_eq!(posix_crc(&bytes), cksum(&bytes));
    }

    /// f8908556: a saved answer is taken only for the bytes that were sent.
    #[test]
    fn a_save_is_taken_as_done_only_for_the_bytes_sent(
        said in any::<u64>(),
        len in 0usize..1 << 20,
        secs in any::<u32>(),
    ) {
        let answer = Ok(ExecOutput {
            code: 0,
            stdout: format!("saved {said} {secs}\n").into_bytes(),
            stderr: Vec::new(),
        });
        let got = interpret(answer, "/f", len, Some("lab"));
        prop_assert_eq!(got.is_ok(), said == len as u64, "{:?}", got);
    }
}

proptest! {
    #![proptest_config(config(16))]

    /// f8908556, 51aeb0f1: a save puts exactly its bytes in the file, under
    /// any name, keeps the file's mode, and leaves no scratch file.
    #[test]
    fn a_save_puts_its_bytes_under_any_name_keeps_the_mode_and_leaves_nothing(
        name in name(),
        bytes in prop::collection::vec(any::<u8>(), 0..2048),
        mode in prop::sample::select(vec![0o600, 0o640, 0o644, 0o660, 0o664, 0o700, 0o755, 0o604]),
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(&name);
        std::fs::write(&path, b"old\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        let at = path.to_str().unwrap();
        let saved = write_sh(at, &bytes, Some(Expected::Seen(seen_there(&path))), None);
        prop_assert!(saved.is_ok(), "{:?}", saved);
        prop_assert_eq!(std::fs::read(&path).unwrap(), bytes);
        prop_assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777, mode);
        let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        prop_assert_eq!(left, vec![std::ffi::OsString::from(&name)]);
    }

    /// f8908556: a save held to what was read never replaces other bytes the
    /// file holds under the same size and second: a conflict, and they stay.
    #[test]
    fn a_save_never_replaces_other_bytes_under_the_stamp_it_was_held_to(
        (read, now) in (1usize..64).prop_flat_map(|n| {
            (prop::collection::vec(any::<u8>(), n), prop::collection::vec(any::<u8>(), n))
        }),
        mine in prop::collection::vec(any::<u8>(), 0..32),
    ) {
        prop_assume!(read != now);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        std::fs::write(&path, &read).unwrap();
        let seen = seen_there(&path);
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::fs::write(&path, &now).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(modified).unwrap();
        let saved = write_sh(path.to_str().unwrap(), &mine, Some(Expected::Seen(seen)), None);
        prop_assert!(matches!(saved, Err(WriteError::Conflict(Some(_)))), "{:?}", saved);
        prop_assert_eq!(std::fs::read(&path).unwrap(), now);
    }
}
