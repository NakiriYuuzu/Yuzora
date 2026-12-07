//! Invariants of host key checks and of Yuzora's own known_hosts file
//! (docs/beta2/research/invariants-security.md), over stated bounds.

use super::*;

const ED_A: &str = "AAAAC3NzaC1lZDI1NTE5AAAAIOus8jPau8gnbpPTvouyRvcckZ4kVeTbopqk2HwyPU9h";
const ED_B: &str = "AAAAC3NzaC1lZDI1NTE5AAAAIH1V/AswXEF8kP3UIGyX789XXA3jRL9/mCihLkTvswU7";
const RSA_C: &str = "AAAAB3NzaC1yc2EAAAADAQABAAABAQDcDYDvIYBSjSLnSRkYj//CUNWNHbIEMPGwx4wKOVudYwfZ1f2BrjWNEK1o93A3ae8VnVQqHZLRTLsIPzvXdBcxLZRuQEMSkO6NcHVnA21C1FAJIi1GMX9nOky7x3oM/a+wCX4bStBvuRs9FF5Cc75upOnU9CeI2ubXsl4BowQq7f5lrD+/fpt/DYo2HFpUaxrVkFlrQasSjZuRPOSenfB3kB/dKukgM9HsZ9ahADnItiPjXge+3yP5gadwMMbCvywvnLb1uSWEVPdHfnzGTrWCRpk9bp0Vuvm4uf6DDVqRMVIs5b1mE2x3phOJJGH/nIjQe3qluvwqRvAe7vPFpYnZ";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yuzora-ssh-kh-inv-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// OpenSSH's `match_pattern`: `*` and `?`, on the lowercased pattern.
fn glob(p: &[u8], s: &[u8]) -> bool {
    match (p.first(), s.first()) {
        (None, _) => s.is_empty(),
        (Some(b'*'), _) => glob(&p[1..], s) || (!s.is_empty() && glob(p, &s[1..])),
        (Some(b'?'), Some(_)) => glob(&p[1..], &s[1..]),
        (Some(a), Some(b)) => a.to_ascii_lowercase() == *b && glob(&p[1..], &s[1..]),
        _ => false,
    }
}

/// OpenSSH's `match_hostname` (plain lists): a negated match wins.
fn openssh_matches(patterns: &str, name: &str) -> bool {
    let mut hit = false;
    for p in patterns.split(',').filter(|p| !p.is_empty()) {
        match p.strip_prefix('!') {
            Some(p) if glob(p.as_bytes(), name.as_bytes()) => return false,
            Some(_) => {}
            None => hit |= glob(p.as_bytes(), name.as_bytes()),
        }
    }
    hit
}

const PATTERNS: [&str; 6] = ["example.com", "EXAMPLE.com", "*.com", "!example.com,*", "other.com", "[example.com]:2222"];
const MARKERS: [&str; 3] = ["", "@revoked ", "@cert-authority "];
const KEYS: [(&str, &str); 3] = [("ssh-ed25519", ED_A), ("ssh-ed25519", ED_B), ("ssh-rsa", RSA_C)];

/// The verdict as OpenSSH reaches it (`check_host_in_hostfile`): a revoked
/// key first, then this key recorded, then another of its type, else unknown.
fn expected(lines: &[(usize, usize, usize)], name: &str, presented: (&str, &str)) -> &'static str {
    let matching: Vec<&(usize, usize, usize)> = lines.iter().filter(|(p, _, _)| openssh_matches(PATTERNS[*p], name)).collect();
    if matching.iter().any(|(_, m, k)| *m == 1 && KEYS[*k].1 == presented.1) {
        "revoked"
    } else if matching.iter().any(|(_, m, k)| *m == 0 && KEYS[*k] == presented) {
        "trusted"
    } else if matching.iter().any(|(_, m, k)| *m == 0 && KEYS[*k].0 == presented.0) {
        "changed"
    } else {
        "unknown"
    }
}

fn kind(v: &Verdict) -> &'static str {
    match v {
        Verdict::Revoked { .. } => "revoked",
        Verdict::Trusted { .. } => "trusted",
        Verdict::Changed { .. } => "changed",
        Verdict::Unknown { .. } => "unknown",
    }
}

#[test]
fn a_revoked_key_is_never_trusted_and_order_never_matters() {
    // Bound: every list of at most 2 lines of 54 (6 host patterns × 3
    // markers × 3 keys): 2,971 lists, each split into two files 3 ways and in
    // both orders, checked for 3 presented keys at example.com:22 and :2222.
    let lines: Vec<(usize, usize, usize)> = (0..6).flat_map(|p| (0..3).flat_map(move |m| (0..3).map(move |k| (p, m, k)))).collect();
    let mut lists: Vec<Vec<(usize, usize, usize)>> = vec![vec![]];
    for a in &lines {
        lists.push(vec![*a]);
        for b in &lines {
            lists.push(vec![*a, *b]);
        }
    }
    assert_eq!(lists.len(), 2_971);
    let dir = scratch("verdicts");
    let text = |ls: &[(usize, usize, usize)]| ls.iter().map(|(p, m, k)| format!("{}{} {} {}\n", MARKERS[*m], PATTERNS[*p], KEYS[*k].0, KEYS[*k].1)).collect::<String>();
    let (one, two) = (dir.join("one"), dir.join("two"));
    for list in &lists {
        let mut orders = vec![list.clone()];
        if list.len() == 2 {
            orders.push(vec![list[1], list[0]]);
        }
        for port in [22, 2222] {
            let name = lookup_name("example.com", port);
            for presented in KEYS {
                let want = expected(list, &name, presented);
                for order in &orders {
                    for split in 0..=order.len() {
                        fs::write(&one, text(&order[..split])).unwrap();
                        fs::write(&two, text(&order[split..])).unwrap();
                        let got = check(&[one.clone(), two.clone()], "example.com", port, presented.0, presented.1);
                        assert_eq!(kind(&got), want, "{:?} split {split} :{port} {}", text(order), presented.0);
                    }
                }
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn trusting_a_host_trusts_that_host_alone() {
    // Bound: 11 host names (pattern characters among them) × ports {22,
    // 2222}, each trusted alone in a fresh file, then checked for every one
    // of the 22 names and ports and 2 more.
    let hosts = ["example.com", "EXAMPLE.com", "*", "*.com", "ex?mple.com", "a,example.com", "!x", "other.com", "[example.com]:2222", "::1", "|1|x|y"];
    let dir = scratch("one-host");
    let mut wrong = Vec::new();
    for host in hosts {
        for port in [22, 2222] {
            let path = dir.join(format!("kh-{}", wrong.len()));
            let _ = fs::remove_file(&path);
            if trust(&path, host, port, "ssh-ed25519", ED_A).is_err() {
                continue;
            }
            for other in hosts.iter().chain(&["example.co", "www.example.com"]) {
                for other_port in [22, 2222] {
                    let trusted = matches!(check(&[path.clone()], other, other_port, "ssh-ed25519", ED_A), Verdict::Trusted { .. });
                    let same = lookup_name(other, other_port) == lookup_name(host, port);
                    if trusted && !same {
                        wrong.push(format!("trusting {host:?}:{port} trusts {other:?}:{other_port}"));
                    }
                    if same && !trusted && !host.starts_with('!') {
                        wrong.push(format!("{host:?}:{port} trusted, yet not after"));
                    }
                }
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn trusting_keeps_every_other_line_byte_for_byte() {
    // Bound: 500 seeded random files of up to 8 lines from 12 kinds (CRLF,
    // comments, blanks, markers, hashed, other hosts and types, bad lines,
    // the replaced entry in two cases), with and without a final newline.
    let pool: [(&str, bool); 12] = [
        ("example.com ssh-ed25519 KEYA\n", true),
        ("EXAMPLE.COM ssh-ed25519 KEYB # old\n", true),
        ("example.com ssh-ed25519 KEYA\r\n", true),
        ("example.com ssh-rsa RSAC\n", false),
        ("@revoked example.com ssh-ed25519 KEYA\n", false),
        ("@cert-authority example.com ssh-ed25519 KEYB\n", false),
        ("example.com,other.com ssh-ed25519 KEYA\n", false),
        ("other.com ssh-ed25519 KEYA\n", false),
        ("# example.com ssh-ed25519 KEYA\n", false),
        ("\n", false),
        ("   \t\n", false),
        ("example.com ssh-ed25519\n", false),
    ];
    let fill = |s: &str| s.replace("KEYA", ED_A).replace("KEYB", ED_B).replace("RSAC", RSA_C);
    let dir = scratch("bytes");
    let path = dir.join("known_hosts");
    let mut rng: u64 = 0x1234_5678_9abc_def1;
    let mut next = |n: usize| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng % n as u64) as usize
    };
    for case in 0..500 {
        let picked: Vec<usize> = (0..next(9)).map(|_| next(pool.len())).collect();
        let mut before = picked.iter().map(|i| fill(pool[*i].0)).collect::<String>();
        if next(3) == 0 && before.ends_with('\n') {
            before.pop();
            if before.ends_with('\r') {
                before.pop();
            }
        }
        fs::write(&path, &before).unwrap();
        trust(&path, "example.com", 22, "ssh-ed25519", ED_B).unwrap();
        let after = fs::read_to_string(&path).unwrap();
        let mut want = String::new();
        for chunk in before.split_inclusive('\n') {
            let replaced = pool.iter().any(|(line, same)| *same && fill(line).trim_end() == chunk.trim_end());
            if !replaced {
                want.push_str(chunk);
            }
        }
        if !want.is_empty() && !want.ends_with('\n') {
            want.push('\n');
        }
        want.push_str(&format!("example.com ssh-ed25519 {ED_B}\n"));
        assert_eq!(after, want, "case {case}: {before:?}");
    }
    fs::remove_dir_all(dir).unwrap();
}


/// OpenSSH's `match_pattern` (match.c) on an already lowercased name.
fn openssh_match(p: &[char], s: &[char]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        Some(('*', rest)) => openssh_match(rest, s) || (!s.is_empty() && openssh_match(p, &s[1..])),
        Some(('?', rest)) => !s.is_empty() && openssh_match(rest, &s[1..]),
        Some((c, rest)) => s.first() == Some(c) && openssh_match(rest, &s[1..]),
    }
}

/// Every word of at most `max` characters of `alphabet`.
fn words(alphabet: &[char], max: usize) -> Vec<Vec<char>> {
    let mut all = vec![vec![]];
    let mut last = all.clone();
    for _ in 0..max {
        last = last.iter().flat_map(|w| alphabet.iter().map(move |c| [w.clone(), vec![*c]].concat())).collect();
        all.extend(last.iter().cloned());
    }
    all
}

#[test]
fn the_pattern_matcher_is_openssh_match_pattern() {
    // Bound: every pattern of at most 4 of {a, b, *, ?} (341) against every
    // name of at most 4 of {a, b, A, *, ?} (781): 266,321 pairs.
    let (patterns, names) = (words(&['a', 'b', '*', '?'], 4), words(&['a', 'b', 'A', '*', '?'], 4));
    assert_eq!((patterns.len(), names.len()), (341, 781));
    for p in &patterns {
        let pattern: String = p.iter().collect();
        for s in &names {
            let name: String = s.iter().collect();
            assert_eq!(crate::config::wildcard_match(&pattern, &name), openssh_match(p, s), "{pattern:?} {name:?}");
        }
    }
}

#[test]
fn a_safe_name_keeps_shell_and_option_characters_out() {
    // Bound: every string of at most 2 characters of the 128 ASCII ones and 6
    // non-ASCII (spaces, a line separator, a BOM, letters): 18,091 strings.
    let shell = ['\'', '\u{60}', '"', '$', '\\', ';', '&', '<', '>', '|', '(', ')', '{', '}'];
    let alphabet: Vec<char> = (0u8..128).map(char::from).chain(['\u{85}', '\u{a0}', '\u{2028}', '\u{3000}', '\u{feff}', '\u{e9}']).collect();
    let all = words(&alphabet, 2);
    assert_eq!(all.len(), 18_091);
    for w in &all {
        let s: String = w.iter().collect();
        if crate::config::safe_name(&s) {
            assert!(!s.is_empty() && !s.starts_with('-'), "{s:?}");
            assert!(w.iter().all(|c| !c.is_whitespace() && !c.is_control() && !shell.contains(c)), "{s:?}");
        }
    }
}
