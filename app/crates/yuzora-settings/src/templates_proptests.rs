//! Properties for the template fixes: a header that never closes says so
//! first and any file name hc runs is a name (99c7f71d); Windows names
//! (55a7deeb, 2ad901d5); a listing cut short (ee5e4067); modes and the size
//! cap (f6e50ce0); POSIX cksum (88c48a34); the remote trash record (2ad901d5);
//! a new template never replaces what is at its name (b954ac91).

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig { cases, failure_persistence: None, ..ProptestConfig::default() }
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("yuzora-templates-prop-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const DEVICES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM0", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "COM¹", "COM²", "COM³", "LPT0", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "LPT¹", "LPT²", "LPT³",
];

/// Percent-decodes a freedesktop `Path=`; None when it isn't all `%xx` and `/`.
fn url_decoded(path: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut rest = path;
    while let Some(c) = rest.chars().next() {
        if c == '/' {
            out.push(b'/');
            rest = &rest[1..];
        } else {
            let hex = rest.strip_prefix('%')?.get(..2)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &rest[3..];
        }
    }
    Some(out)
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn a_header_that_never_closes_is_never_closes_whatever_is_in_it(lines in prop::collection::vec("[^\n]{0,20}", 0..6)) {
        prop_assume!(lines.iter().all(|l| l.trim_end() != "---"));
        let text = format!("---\n{}", lines.join("\n"));
        prop_assert_eq!(parse(&text), Err(ParseError::NeverCloses));
    }

    #[test]
    fn every_file_name_hc_runs_is_a_template_name(name in "[^/\\\\.\\p{Cc}][^/\\\\\\p{Cc}]{0,40}", bad in "[/\\\\\\p{Cc}]", at in any::<prop::sample::Index>()) {
        prop_assume!(name.len() <= 200);
        prop_assert!(valid_name(&name), "{:?}", name);
        let cut = name.char_indices().map(|(i, _)| i).chain([name.len()]).collect::<Vec<_>>();
        let i = cut[at.index(cut.len())];
        let spoiled = format!("{}{bad}{}", &name[..i], &name[i..]);
        prop_assert!(!valid_name(&spoiled), "{:?}", spoiled);
        let hidden = format!(".{name}");
        prop_assert!(!valid_name(&hidden), "{:?}", hidden);
    }

    #[test]
    fn a_device_name_is_no_windows_name_in_any_case_or_with_any_extension(device in prop::sample::select(DEVICES), upper in prop::collection::vec(any::<bool>(), 4), ext in prop::option::of("[a-z0-9]{1,4}"), spaces in " {0,2}") {
        let base: String = device.chars().zip(&upper).map(|(c, u)| if *u { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() }).collect();
        let name = match ext {
            Some(ext) => format!("{base}{spaces}.{ext}"),
            None => base,
        };
        prop_assert!(!windows_name(&name), "{:?}", name);
        let codes = |windows: bool| check_for(&name, &json!({ "command": "pi" }), "b", windows).into_iter().map(|i| i.code).collect::<Vec<_>>();
        prop_assert_eq!(codes(true), ["name_windows"]);
        prop_assert!(codes(false).is_empty(), "elsewhere hc runs {:?}", name);
    }

    #[test]
    fn a_name_is_a_windows_name_unless_windows_forbids_it(a in "[a-z0-9 _-]{0,6}[a-z0-9_-]", b in "[a-z0-9 _-]{0,6}[a-z0-9_-]", forbidden in prop::sample::select(vec!['<', '>', ':', '"', '|', '?', '*'])) {
        let device = |n: &str| DEVICES.iter().any(|d| n.split('.').next().unwrap_or(n).trim_end().eq_ignore_ascii_case(d));
        prop_assume!(!device(&a));
        prop_assert!(windows_name(&a), "{:?}", a);
        for spoiled in [format!("{a}{forbidden}{b}"), format!("{a}."), format!("{a} ")] {
            prop_assert!(!windows_name(&spoiled), "{:?}", spoiled);
        }
    }

    #[test]
    fn a_listing_cut_short_never_reads_as_whole(dir in "/[a-z/]{1,20}", entries in prop::collection::vec(("[a-z]{1,8}", "[^\u{1d}\u{1e}\u{1f}]{0,30}"), 0..5), at in any::<prop::sample::Index>()) {
        let body: String = entries.iter().map(|(n, t)| format!("\u{1e}{n}.md\u{1f}{t}")).collect();
        let whole = format!("{dir}\n{body}\u{1d}");
        prop_assert!(parse_remote_list(&whole).is_some());
        let cuts: Vec<usize> = whole.char_indices().map(|(i, _)| i).collect();
        let cut = &whole[..cuts[at.index(cuts.len())]];
        prop_assert!(parse_remote_list(cut).is_none(), "{:?}", cut);
    }
}

proptest! {
    #![proptest_config(config(32))]

    #[cfg(unix)]
    #[test]
    fn an_edit_keeps_the_mode_the_template_had(mode in prop::sample::select(vec![0o400u32, 0o440, 0o444, 0o600, 0o640, 0o644, 0o660, 0o664, 0o666, 0o700, 0o744, 0o755]), one in "[a-z\n]{0,40}", two in "[a-z\n]{0,40}") {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("mode");
        let file = d.join("rev.md");
        std::fs::write(&file, &one).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode)).unwrap();
        let saved = save(&d, "rev", &two, Some(&one), None);
        let (now, text) = (std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, std::fs::read_to_string(&file).unwrap());
        let _ = std::fs::remove_dir_all(&d);
        prop_assert!(saved.is_ok(), "{:?}", saved);
        prop_assert_eq!((now, text), (mode, two));
    }

    #[test]
    fn a_template_past_max_file_is_refused_and_leaves_the_file(extra in 1usize..4096, existing in any::<bool>()) {
        let d = scratch("big");
        let big = "x".repeat(MAX_FILE as usize + extra);
        let file = d.join("rev.md");
        if existing {
            std::fs::write(&file, "old").unwrap();
        }
        let saved = save(&d, "rev", &big, existing.then_some("old"), None).map_err(|e| e.code());
        let left = std::fs::read_to_string(&file).ok();
        let _ = std::fs::remove_dir_all(&d);
        prop_assert_eq!(saved, Err("too_large"));
        prop_assert_eq!(left, existing.then(|| "old".to_owned()));
    }

    #[cfg(unix)]
    #[test]
    fn cksum_is_what_the_other_machines_cksum_prints(bytes in prop::collection::vec(any::<u8>(), 0..2048)) {
        use std::io::Write;
        let program = ["/usr/bin/cksum", "/bin/cksum"].into_iter().find(|p| Path::new(p).exists()).unwrap();
        let mut cmd = std::process::Command::new(program);
        yuzora_core::spawn::no_window(&mut cmd);
        let mut child = cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(&bytes).unwrap();
        let out = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
        let printed = out.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
        prop_assert_eq!(cksum(&bytes), printed);
    }

    /// Run with only the tools the scripts need on PATH (no gio, no `trash`),
    /// so the freedesktop record is written by hand, never a real trash.
    #[cfg(unix)]
    #[test]
    fn a_remote_trash_record_names_the_file_it_took(name in "[a-zA-Z0-9 %#?&+=é字_-]{1,12}") {
        prop_assume!(valid_name(&name));
        let d = scratch("rtrash");
        let bin = d.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for tool in ["mkdir", "mv", "date", "od"] {
            let found = ["/bin", "/usr/bin"].iter().map(|p| Path::new(p).join(tool)).find(|p| p.exists()).unwrap();
            std::os::unix::fs::symlink(found, bin.join(tool)).unwrap();
        }
        let file = d.join(format!("config/herdr-core/templates/{name}.md"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "x").unwrap();
        let mut cmd = std::process::Command::new("/bin/sh");
        yuzora_core::spawn::no_window(&mut cmd);
        let out = cmd.arg("-c").arg(remote_trash_script()).arg("sh").arg(&name)
            .env("XDG_CONFIG_HOME", d.join("config")).env("XDG_DATA_HOME", d.join("data")).env("PATH", &bin).output().unwrap();
        let info = std::fs::read_to_string(d.join(format!("data/Trash/info/{name}.md.trashinfo"))).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&d);
        prop_assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
        let path = info.lines().find_map(|l| l.strip_prefix("Path=")).unwrap_or_default();
        prop_assert_eq!(url_decoded(path), Some(file.to_string_lossy().into_owned().into_bytes()), "Path={}", path);
    }

    #[cfg(unix)]
    #[test]
    fn a_new_template_never_replaces_what_is_at_its_name(name in "[a-z]{1,8}", what in 0u8..3, text in "[a-z]{0,20}") {
        let d = scratch("fresh");
        let (target, outside) = (d.join(format!("{name}.md")), d.join("outside/elsewhere.md"));
        std::fs::create_dir_all(outside.parent().unwrap()).unwrap();
        match what {
            0 => std::fs::write(&target, "mine").unwrap(),
            1 => std::os::unix::fs::symlink(&outside, &target).unwrap(),
            _ => {
                std::fs::write(&outside, "mine").unwrap();
                std::os::unix::fs::symlink(&outside, &target).unwrap();
            }
        }
        let saved = save(&d, &name, &text, None, None).map_err(|e| e.code());
        let at = std::fs::symlink_metadata(&target).map(|m| m.file_type().is_symlink()).ok();
        let (mine, there) = (std::fs::read_to_string(&target).ok(), std::fs::read_to_string(&outside).ok());
        let names: Vec<String> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        let _ = std::fs::remove_dir_all(&d);
        prop_assert_eq!(saved, Err("exists"));
        match what {
            0 => prop_assert_eq!((at, mine), (Some(false), Some("mine".to_owned()))),
            1 => prop_assert_eq!((at, there), (Some(true), None), "nothing written through a broken link"),
            _ => prop_assert_eq!((at, there), (Some(true), Some("mine".to_owned()))),
        }
        prop_assert!(names.iter().all(|n| !n.starts_with('.')), "no temporary file left: {:?}", names);
    }
}
