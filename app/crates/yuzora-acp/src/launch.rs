//! How each agent starts as an ACP server: one table, keyed by Herdr's
//! program key (`PaneInfo.program.key`: "claude", "codex", …).

/// An agent's ACP launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launcher {
    pub agent: &'static str,
    /// For people: the agent's name.
    pub label: &'static str,
    pub argv: &'static [&'static str],
}

pub const LAUNCHERS: &[Launcher] = &[
    Launcher { agent: "claude", label: "Claude Code", argv: &["npx", "-y", "@agentclientprotocol/claude-agent-acp"] },
    Launcher { agent: "codex", label: "Codex", argv: &["npx", "-y", "@zed-industries/codex-acp"] },
    // gemini-cli 0.72: `--acp` (`--experimental-acp` is the deprecated name).
    Launcher { agent: "gemini", label: "Gemini", argv: &["gemini", "--acp"] },
    Launcher { agent: "opencode", label: "OpenCode", argv: &["opencode", "acp"] },
];

/// Debug builds only: a JSON array of strings, the program that every
/// launcher starts instead (a scripted agent for tests and local runs).
/// Release builds never read it.
pub const TEST_AGENT_ENV: &str = "YUZORA_ACP_TEST_AGENT";

pub fn find(agent: &str) -> Option<&'static Launcher> {
    LAUNCHERS.iter().find(|l| l.agent == agent)
}

/// What to run for `launcher`: its argv, or the debug override.
pub fn argv(launcher: &Launcher) -> Vec<String> {
    let test = if cfg!(debug_assertions) && option_env!("HERDR_APP_RELEASE").is_none() {
        std::env::var(TEST_AGENT_ENV).ok()
    } else {
        None
    };
    test.and_then(|json| test_argv(&json)).unwrap_or_else(|| launcher.argv.iter().map(|s| (*s).to_owned()).collect())
}

fn test_argv(json: &str) -> Option<Vec<String>> {
    serde_json::from_str::<Vec<String>>(json).ok().filter(|a| !a.is_empty())
}

/// The command line that starts `argv` the way Herdr starts the agent's
/// terminal: on Unix through the person's login shell (`-lic`), so it finds
/// `npx` and the agent where their shell does; on Windows through `cmd /c`,
/// so `npx.cmd` is found. A shell this can't pass arguments to runs it as is.
pub fn command_line(argv: Vec<String>, shell: Option<&str>) -> Vec<String> {
    if cfg!(windows) {
        return ["cmd".to_owned(), "/c".to_owned()].into_iter().chain(argv).collect();
    }
    let posix = |s: &str| {
        let name = s.rsplit('/').next().unwrap_or(s);
        matches!(name, "zsh" | "bash" | "sh" | "dash" | "ksh")
    };
    match shell.filter(|s| posix(s)) {
        Some(shell) => [shell, "-lic", "exec \"$@\"", "yuzora-acp"].into_iter().map(str::to_owned).chain(argv).collect(),
        None => argv,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_launcher_is_keyed_by_a_herdr_agent_key() {
        let programs: serde_json::Value = serde_json::from_str(include_str!("../../../defaults/programs.json")).unwrap();
        for l in LAUNCHERS {
            let entry = &programs["programs"][l.agent];
            assert!(entry.is_object(), "{} is not a program key", l.agent);
            assert_eq!(entry["name"], l.label, "{}", l.agent);
            assert!(!l.argv.is_empty());
        }
        assert_eq!(find("claude").map(|l| l.argv[2]), Some("@agentclientprotocol/claude-agent-acp"));
        assert_eq!(find("nvim"), None);
        assert_eq!(find("agent"), None, "an agent Herdr doesn't know has no launcher");
    }

    #[test]
    fn the_test_agent_is_a_non_empty_argv() {
        assert_eq!(test_argv(r#"["/x/fake","--fast"]"#), Some(vec!["/x/fake".into(), "--fast".into()]));
        assert_eq!(test_argv("[]"), None);
        assert_eq!(test_argv("/x/fake"), None);
    }

    #[cfg(unix)]
    #[test]
    fn posix_login_shells_wrap_the_command() {
        let argv = vec!["npx".to_owned(), "-y".to_owned(), "a b".to_owned()];
        assert_eq!(
            command_line(argv.clone(), Some("/bin/zsh")),
            ["/bin/zsh", "-lic", "exec \"$@\"", "yuzora-acp", "npx", "-y", "a b"]
        );
        assert_eq!(command_line(argv.clone(), Some("/opt/homebrew/bin/fish")), argv);
        assert_eq!(command_line(argv.clone(), None), argv);
    }
}
