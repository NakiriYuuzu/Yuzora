//! Properties for the fixes to the trust scan's rules (see each test's note).

use super::*;
use proptest::prelude::*;

/// A scheme as git's `transport_get` reads one: a letter or digit, then those or `+`, `-`, `.`.
fn scheme() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        proptest::sample::select(OWN_SCHEMES.to_vec()).prop_map(str::to_owned),
        proptest::sample::select(OWN_SCHEMES.to_vec()).prop_map(|s| s.to_ascii_uppercase()),
        "[a-zA-Z0-9][a-zA-Z0-9+.-]{0,6}",
    ]
}

/// git's rule (`transport.c`, `transport_get`): `<scheme>::` goes to a remote helper, and so does
/// `<scheme>://` for a scheme git does not serve itself (compared case and all).
fn git_hands_to_a_helper(scheme: &str, sep: &str) -> bool {
    sep == "::" || (sep == "://" && !scheme.is_empty() && !OWN_SCHEMES.contains(&scheme))
}

// Test code, as spawn.rs's guard (which reads each file alone) sees it: it starts programs.
#[cfg(test)]
proptest! {
    // 577428c3, 7bb8c382: a URL names a remote helper exactly when git would hand it to one, for every key a URL
    // or a remote name stands in. `zz://payload` (an unknown `<scheme>://`) went to `git-remote-zz` unasked.
    #[test]
    fn a_url_counts_exactly_when_git_hands_it_to_a_helper(
        scheme in scheme(),
        sep in proptest::sample::select(vec!["::", "://", ":", ":/", "@", ""]),
        // Starts with none of a scheme's characters, `:` or `/`: the scheme and separator stay as drawn.
        rest in prop_oneof![Just(String::new()), "[@ ~][ -~]{0,10}"],
    ) {
        let url = format!("{scheme}{sep}{rest}");
        let helper = git_hands_to_a_helper(&scheme, sep);
        for key in ["remote.o.url", "remote.o.pushurl", "submodule.s.url", "branch.main.remote", "branch.main.pushremote", "remote.pushdefault"] {
            prop_assert_eq!(names_program(key, &url), helper, "{} = {:?}", key, url);
        }
        // A group's value is split at whitespace: only a URL without any stays one member.
        if !url.contains(char::is_whitespace) {
            prop_assert_eq!(names_program("remotes.all", &format!("origin {url}")), helper, "a group's member {:?}", url);
        }
    }

    // 7a67f763: an insteadOf whose replacement some URL's rest can make into a helper URL counts. Whatever a URL
    // goes on with, if `to` + that names a helper, `url.<to>.insteadOf` was already counted (`ext:` + `:sh …`).
    #[test]
    fn an_insteadof_counts_when_any_rest_makes_it_a_helper(
        to in (scheme(), proptest::sample::select(vec!["", ":", ":/", "::", "://", "@", "/"]), prop_oneof![Just(String::new()), "[ -~]{1,4}".boxed()])
            .prop_map(|(s, sep, more)| format!("{s}{sep}{more}")),
        // What a URL goes on with: often the `:` or `/` that would finish a helper's `::` or `://`.
        rest in prop_oneof!["[:/]{1,3}[ -~]{0,6}", "[ -~]{0,8}"],
    ) {
        let url = format!("{to}{rest}");
        if names_helper(&url) {
            prop_assert!(names_program(&format!("url.{to}.insteadof"), "P"), "url.{to}.insteadOf can make {url:?}");
            prop_assert!(names_program(&format!("url.{to}.pushinsteadof"), "P"), "url.{to}.pushInsteadOf can make {url:?}");
        }
    }

    // 26b4aeab: only the exact values git reads as a boolean (fsmonitor) or a built-in update mode pass, in any
    // ASCII case; anything around them (a space, a tab, a no-break space) makes a value git runs as a program.
    #[test]
    fn only_the_exact_builtin_values_pass(
        word in proptest::sample::select(vec!["true", "false", "yes", "no", "on", "off", "1", "0"]),
        mode in proptest::sample::select(vec!["checkout", "rebase", "merge", "none"]),
        upper in proptest::collection::vec(any::<bool>(), 8),
        pad in "[ \t\u{a0}\u{3000}\n]{1,3}",
        before in any::<bool>(),
    ) {
        let case = |w: &str| w.chars().zip(upper.iter().cycle()).map(|(c, u)| if *u { c.to_ascii_uppercase() } else { c }).collect::<String>();
        let padded = |w: &str| if before { format!("{pad}{w}") } else { format!("{w}{pad}") };
        prop_assert!(!names_program("core.fsmonitor", &case(word)));
        prop_assert!(names_program("core.fsmonitor", &padded(&case(word))));
        prop_assert!(!names_program("submodule.x.update", &case(mode)));
        prop_assert!(names_program("submodule.x.update", &padded(&case(mode))));
        let command = format!("!{}", case(mode));
        prop_assert!(names_program("submodule.x.update", &command));
    }

    // bf9705df: the scan's grep picks a gitlink out of `ls-files -s` by the type bits of its mode, as git does
    // (`S_ISGITLINK`), so `160755` or `360000` from an index made by hand counts; `^160000 ` missed them.
    #[cfg(unix)]
    #[test]
    fn the_scan_tells_a_gitlink_by_its_type_bits(modes in proptest::collection::vec(prop_oneof![0u32..0o1000000, 0o160000u32..0o170000, 0u32..0o10000000], 1..64)) {
        let pattern = SCAN_SCRIPT.split("grep -e '").nth(1).and_then(|s| s.split('\'').next()).unwrap();
        prop_assert!(pattern.starts_with('^') && pattern.ends_with(' '), "{}", pattern);
        let input: String = modes.iter().map(|m| format!("{m:06o} 0000000000000000000000000000000000000000 0\tp\n")).collect();
        let mut grep = std::process::Command::new("grep")
            .env("LC_ALL", "C")
            .args(["-e", pattern])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::io::Write::write_all(&mut grep.stdin.take().unwrap(), input.as_bytes()).unwrap();
        let out = String::from_utf8(grep.wait_with_output().unwrap().stdout).unwrap();
        let picked: Vec<&str> = out.lines().map(|l| l.split(' ').next().unwrap()).collect();
        let gitlinks: Vec<String> = modes.iter().filter(|m| *m & 0o170000 == 0o160000).map(|m| format!("{m:06o}")).collect();
        prop_assert_eq!(picked, gitlinks);
    }
}
