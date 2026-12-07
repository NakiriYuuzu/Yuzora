//! Properties of the Files lane's file operations: what the fixes to them
//! restored, over generated inputs (pure parsers, and saves and renames in a
//! throwaway folder).
#![cfg(unix)]

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use super::*;

use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

fn env_key() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("GIT_ALLOW_PROTOCOL".to_owned()),
        Just("GIT_NO_LAZY_FETCH".to_owned()),
        "[A-Z0-9_]{1,12}",
    ]
}

/// A name the listing script prints: UTF-8, or not.
fn listed_name(i: usize, utf8: bool, base: &str) -> Vec<u8> {
    let mut name = format!("{base}{i}").into_bytes();
    if !utf8 {
        name.push(0xff);
    }
    name
}

/// What a test folder read gives: an entry, or a failed read.
#[derive(Clone, Debug)]
enum Read {
    Entry { name: Vec<u8>, kind: Result<(bool, bool), io::ErrorKind> },
    Fails,
}

struct Fake(OsString, Result<(bool, bool), io::ErrorKind>);

impl Listed for Fake {
    fn name(&self) -> OsString {
        self.0.clone()
    }

    fn kind(&self) -> io::Result<(bool, bool)> {
        self.1.map_err(io::Error::from)
    }
}

fn read_strategy() -> impl Strategy<Value = Read> {
    prop_oneof![
        8 => (
            prop_oneof![
                "[a-zA-Z0-9 ._-]{1,6}".prop_map(String::into_bytes),
                Just(b".git".to_vec()),
                "[a-z]{1,3}".prop_map(|n| [n.as_bytes(), b"\xff"].concat()),
            ],
            prop_oneof![
                6 => any::<(bool, bool)>().prop_map(Ok),
                1 => Just(Err(io::ErrorKind::NotFound)),
                1 => Just(Err(io::ErrorKind::PermissionDenied)),
            ],
        )
            .prop_map(|(name, kind)| Read::Entry { name, kind }),
        1 => Just(Read::Fails),
    ]
}

fn names(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(|e| e.name.as_str()).collect()
}

proptest! {
    #![proptest_config(config(256))]

    /// 7a5a79e6, 1d630ee2: whatever a request already sets, what runs fetches
    /// nothing a partial clone lacks and lets no transport through, the file
    /// one included: the last word on each is OFFLINE's.
    #[test]
    fn offline_wins_over_any_environment_a_request_carries(
        env in prop::collection::vec((env_key(), "[a-z0-9:+ ]{0,8}"), 0..6),
    ) {
        let req = env
            .iter()
            .fold(ExecRequest::new("git", ["status"]), |req, (k, v)| req.env(k.as_str(), v.as_str()));
        let ran = offline(req);
        let mut seen = HashMap::new();
        for (k, v) in &ran.env {
            seen.insert(k.as_str(), v.as_str());
        }
        prop_assert_eq!(seen.get("GIT_ALLOW_PROTOCOL").copied(), Some(""));
        prop_assert_eq!(seen.get("GIT_NO_LAZY_FETCH").copied(), Some("1"));
        for (k, v) in &env {
            if !k.starts_with("GIT_") || !OFFLINE.iter().any(|(o, _)| o == k) {
                let last = env.iter().rev().find(|(k2, _)| k2 == k).map(|(_, v)| v.as_str());
                prop_assert_eq!(seen.get(k.as_str()).copied(), last, "{}={}", k, v);
            }
        }
    }

    /// 172a3cdb, 5df6bb0c: a folder listed on another machine shows only names
    /// that can be opened as they are (UTF-8, not a name with a newline,
    /// which the script prints as `?`), each file with its own size, and says
    /// when it left one out; a name left out still counts toward the cut.
    #[test]
    fn a_remote_listing_shows_only_names_it_can_open_each_with_its_own_size(
        limit in 0usize..6,
        rows in prop::collection::vec(
            (prop::sample::select(vec![b'd', b'f', b'l', b'L', b'?']), any::<bool>(), 0u64..1 << 40, "[a-zA-Z ._-]{1,4}"),
            0..8,
        ),
    ) {
        let rows: Vec<_> = rows.into_iter().take(limit + 1).collect();
        let mut out = Vec::new();
        let mut sizes = String::new();
        let mut want = Vec::new();
        let mut left_out = false;
        for (i, (kind, utf8, size, base)) in rows.iter().enumerate() {
            let name = if *kind == b'?' { Vec::new() } else { listed_name(i, *utf8, base) };
            out.extend([*kind, 0]);
            out.extend(&name);
            out.push(0);
            if *kind == b'f' {
                sizes.push_str(&format!("{size}\n"));
            }
            match String::from_utf8(name) {
                Ok(name) if *kind != b'?' => {
                    if !skipped(&name) {
                        want.push(Entry {
                            hidden: name.starts_with('.'),
                            dir: matches!(kind, b'd' | b'L'),
                            link: matches!(kind, b'l' | b'L'),
                            size: if *kind == b'f' { *size } else { 0 },
                            name,
                        });
                    }
                }
                _ => left_out = true,
            }
        }
        out.extend(b"-\0");
        out.extend(sizes.as_bytes());
        sort_entries(&mut want);
        want.truncate(limit);
        let got = parse_listing(&out, limit);
        prop_assert_eq!(&got.entries, &want);
        prop_assert_eq!(got.truncated, rows.len() > limit);
        prop_assert_eq!(got.skipped, left_out);
    }

    /// 0352b702, a85cf5e1: a folder read as it goes, keeping only the first
    /// `limit + 1` however big it is, keeps the entries a whole read would; and
    /// a name that is not UTF-8, a kind that cannot be read or a read that
    /// fails is said to be left out, while an entry gone meanwhile is not.
    #[test]
    fn a_folder_read_as_it_goes_keeps_what_a_whole_read_would(
        limit in 0usize..5,
        reads in prop::collection::vec(read_strategy(), 0..40),
    ) {
        let mut want = Vec::new();
        let mut unreadable = false;
        for read in &reads {
            let Read::Entry { name, kind } = read else {
                unreadable = true;
                break;
            };
            let Ok(name) = String::from_utf8(name.clone()) else {
                unreadable = true;
                continue;
            };
            if skipped(&name) {
                continue;
            }
            match kind {
                Ok((dir, link)) => want.push(Entry {
                    hidden: name.starts_with('.'),
                    name,
                    dir: *dir,
                    link: *link,
                    size: 0,
                }),
                Err(io::ErrorKind::NotFound) => {}
                Err(_) => unreadable = true,
            }
        }
        sort_entries(&mut want);
        let fed = reads.into_iter().map(|read| match read {
            Read::Entry { name, kind } => Ok(Fake(OsString::from_vec(name), kind)),
            Read::Fails => Err(io::Error::other("EIO")),
        });
        let (mut got, flagged) = read_entries(fed, limit);
        sort_entries(&mut got);
        prop_assert_eq!(flagged, unreadable);
        prop_assert_eq!(got.len() > limit, want.len() > limit);
        got.truncate(limit);
        want.truncate(limit);
        prop_assert_eq!(names(&got), names(&want));
        prop_assert_eq!(got, want);
    }
}

/// The file as a read of it here leaves it.
fn seen_here(path: &Path) -> Seen {
    let bytes = std::fs::read(path).unwrap();
    Seen {
        stamp: stat_local(path).unwrap().unwrap(),
        hash: content_hash(&bytes),
        crc: crate::remote_write::posix_crc(&bytes),
    }
}

proptest! {
    #![proptest_config(config(64))]

    /// cf4cf045, e56ff661, 8ae9713f: a save held to what was read never
    /// replaces other bytes the file holds under the same stamp (a coarse
    /// clock, a same-length rewrite): it is a conflict, and the file keeps them.
    #[test]
    fn a_save_never_replaces_other_bytes_under_the_stamp_it_was_held_to(
        (read, now) in (1usize..64).prop_flat_map(|n| {
            (prop::collection::vec(any::<u8>(), n), prop::collection::vec(any::<u8>(), n))
        }),
        mine in "[a-z\n]{0,16}",
    ) {
        prop_assume!(read != now);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        std::fs::write(&path, &read).unwrap();
        let seen = seen_here(&path);
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::fs::write(&path, &now).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(modified).unwrap();
        prop_assert_eq!(stat_local(&path).unwrap(), Some(seen.stamp));
        let saved = write_text(path.to_str().unwrap(), &mine, Eol::Lf, false, Some(Expected::Seen(seen)));
        prop_assert!(matches!(saved, Err(WriteError::Conflict(Some(_)))), "{:?}", saved);
        prop_assert_eq!(std::fs::read(&path).unwrap(), now);
    }

    /// 47963fe1: a forced save of a file seen deleted puts it back only while it
    /// is still missing, here and through the machine's script: a file made at
    /// that name since is a conflict and keeps its bytes.
    #[test]
    fn a_forced_save_of_a_deleted_file_never_replaces_one_made_since(
        made in prop::option::of(prop::collection::vec(any::<u8>(), 0..64)),
        mine in "[a-z\n]{0,16}",
        through_the_script in any::<bool>(),
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        if let Some(made) = &made {
            std::fs::write(&path, made).unwrap();
        }
        let at = path.to_str().unwrap();
        let saved = if through_the_script {
            crate::remote_write::write_sh(at, mine.as_bytes(), Some(Expected::Missing), None)
        } else {
            write_text(at, &mine, Eol::Lf, false, Some(Expected::Missing))
        };
        match made {
            Some(made) => {
                prop_assert!(matches!(saved, Err(WriteError::Conflict(Some(_)))), "{:?}", saved);
                prop_assert_eq!(std::fs::read(&path).unwrap(), made);
            }
            None => {
                prop_assert!(saved.is_ok(), "{:?}", saved);
                prop_assert_eq!(std::fs::read(&path).unwrap(), mine.as_bytes());
            }
        }
    }

    /// 490f8eee: a rename here never replaces what is at the new name, a link
    /// (even to nothing) or an empty folder included: both stay as they were.
    /// A free name takes the very entry.
    #[test]
    fn a_rename_here_never_replaces_what_is_at_the_new_name(
        from_name in "[a-zA-Z0-9 '$-]{1,8}",
        to_name in "[a-zA-Z0-9 '$-]{1,8}",
        folder in any::<bool>(),
        there in prop::option::of(0u8..4),
    ) {
        use std::os::unix::fs::MetadataExt as _;
        prop_assume!(from_name.to_lowercase() != to_name.to_lowercase());
        for name in [&from_name, &to_name] {
            prop_assume!(!["nothing", "elsewhere"].contains(&name.to_lowercase().as_str()));
        }
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join(&from_name), dir.path().join(&to_name));
        if folder {
            std::fs::create_dir(&from).unwrap();
            std::fs::write(from.join("inside"), b"in").unwrap();
        } else {
            std::fs::write(&from, b"from").unwrap();
        }
        let elsewhere = dir.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        match there {
            Some(0) => std::fs::write(&to, b"to").unwrap(),
            Some(1) => std::fs::create_dir(&to).unwrap(),
            Some(2) => std::os::unix::fs::symlink(&elsewhere, &to).unwrap(),
            Some(_) => std::os::unix::fs::symlink(dir.path().join("nothing"), &to).unwrap(),
            None => {}
        }
        let before = std::fs::symlink_metadata(&from).unwrap().ino();
        let target_before = std::fs::symlink_metadata(&to).ok().map(|m| m.ino());
        let done = rename(from.to_str().unwrap(), to.to_str().unwrap(), None);
        if there.is_some() {
            prop_assert!(done.is_err(), "{:?}", done);
            prop_assert_eq!(std::fs::symlink_metadata(&from).unwrap().ino(), before);
            prop_assert_eq!(std::fs::symlink_metadata(&to).ok().map(|m| m.ino()), target_before);
            prop_assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
        } else {
            prop_assert!(done.is_ok(), "{:?}", done);
            prop_assert!(std::fs::symlink_metadata(&from).is_err());
            prop_assert_eq!(std::fs::symlink_metadata(&to).unwrap().ino(), before);
        }
    }
}
