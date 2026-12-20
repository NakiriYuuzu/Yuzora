//! Session-only context indicators for interactive agents started in the chat layout.
//! Leave custom launches, status commands and settings files alone.
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;

fn settings(path: &Path) -> Option<Value> {
    if !path.try_exists().ok()? {
        return Some(json!({}));
    }
    if !path.is_file() {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let value: Value = serde_json::from_reader(file.take(1 << 20)).ok()?;
    value.is_object().then_some(value)
}

/// Claude Code can use a smaller auto-compact window than the model's
/// theoretical capacity. Count the last request against that ceiling once.
pub(crate) fn claude_limit(home: &Path) -> Option<u64> {
    let user = settings(&home.join(".claude/settings.json"))?;
    let value = &user["env"]["CLAUDE_CODE_AUTO_COMPACT_WINDOW"];
    let env = (home == crate::home()).then(|| std::env::var("CLAUDE_CODE_AUTO_COMPACT_WINDOW").ok()).flatten();
    let raw = env.or_else(|| value.as_str().map(str::to_owned)).or_else(|| value.as_u64().map(|n| n.to_string()))?;
    let raw = raw.trim().replace('_', "").to_ascii_lowercase();
    let (count, scale) = if let Some(k) = raw.strip_suffix('k') {
        (k, 1000)
    } else if let Some(m) = raw.strip_suffix('m') {
        (m, 1_000_000)
    } else {
        (raw.as_str(), 1)
    };
    count.parse::<u64>().ok()?.checked_mul(scale).filter(|n| *n >= 100_000)
}

fn indicator(agent: &str, home: &Path, cwd: &Path, exe: &Path) -> Option<Value> {
    match agent {
        "agy" => {
            let config = settings(&home.join(".gemini/antigravity-cli/settings.json"))?;
            let mut items = match config.get("usageIndicators") {
                None => vec![],
                Some(v) => v.as_array()?.iter().map(Value::as_str).collect::<Option<Vec<_>>>()?,
            };
            if items.contains(&"context") {
                return None;
            }
            items.push("context");
            Some(json!({"usageIndicators":items}))
        }
        "claude" => {
            // Never relay an existing command, or replace a project status line.
            // The only command we supply is our own executable, without user input.
            if settings(&home.join(".claude/settings.json"))?.get("statusLine").is_some() {
                return None;
            }
            for dir in cwd.ancestors().take_while(|dir| *dir != home) {
                for name in [".claude/settings.json", ".claude/settings.local.json"] {
                    if settings(&dir.join(name))?.get("statusLine").is_some() {
                        return None;
                    }
                }
                if dir.join(".git").exists() {
                    break;
                }
            }
            let path = exe.to_str()?;
            if !exe.is_absolute() || !path.chars().all(|c| c.is_alphanumeric() || " /\\._-:()".contains(c)) {
                return None;
            }
            let command = format!("\"{path}\" {} --statusline", crate::CHILD_ARG);
            Some(json!({"statusLine":{"type":"command","command":command}}))
        }
        _ => None,
    }
}

pub fn context_indicator(argv: &mut Vec<String>, cwd: &Path) {
    let [agent] = argv.as_slice() else { return };
    if !matches!(agent.as_str(), "agy" | "claude") || !cwd.is_absolute() {
        return;
    }
    if agent == "claude" && std::env::var_os("CLAUDE_CONFIG_DIR").is_some() {
        return;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(config) = indicator(agent, &crate::home(), cwd, &exe)
    {
        argv.extend(["--settings".to_string(), config.to_string()]);
    }
}

fn status_line(input: impl Read) -> Option<String> {
    let data: Value = serde_json::from_reader(input.take(1 << 20)).ok()?;
    let window = &data["context_window"];
    let left =
        window["remaining_percentage"].as_f64().or_else(|| window["used_percentage"].as_f64().map(|p| 100.0 - p))?;
    (0.0..=100.0).contains(&left).then(|| format!("Context {left:.0}% left"))
}

pub(crate) fn print_status() {
    if let Some(text) = status_line(std::io::stdin().lock()) {
        println!("{text}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_command_only_emits_the_context_value() {
        for (json, want) in [
            (
                r#"{"context_window":{"remaining_percentage":79},"rate_limits":{"seven_day":{"used_percentage":17}}}"#,
                Some("Context 79% left"),
            ),
            (r#"{"context_window":{"used_percentage":100}}"#, Some("Context 0% left")),
            (r#"{"context_window":{"remaining_percentage":null}}"#, None),
            (r#"{"context_window":{"remaining_percentage":-1}}"#, None),
            ("not JSON", None),
        ] {
            assert_eq!(status_line(json.as_bytes()).as_deref(), want);
        }
    }

    #[test]
    fn launches_preserve_user_choices_and_only_enable_status_for_this_command() {
        let root = std::env::temp_dir().join(crate::random_hex(12));
        let home = root.join("home");
        let cwd = home.join("repo/src");
        let exe = root.join("Yuzora App/Yuzora");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(home.join(".gemini/antigravity-cli")).unwrap();
        std::fs::create_dir_all(home.join("repo/.claude")).unwrap();
        let start = |agent| indicator(agent, &home, &cwd, &exe);
        assert_eq!(start("agy").unwrap(), json!({"usageIndicators":["context"]}));
        let settings = home.join(".gemini/antigravity-cli/settings.json");
        std::fs::write(&settings, r#"{"usageIndicators":["quota"],"statusLine":{"command":"example"}}"#).unwrap();
        assert_eq!(start("agy").unwrap(), json!({"usageIndicators":["quota","context"]}));
        std::fs::write(&settings, r#"{"usageIndicators":["context"]}"#).unwrap();
        assert!(start("agy").is_none());
        assert!(start("codex").is_none());
        assert!(indicator("claude", &home, &cwd, &root.join("$(unsafe)")).is_none());
        assert_eq!(
            start("claude").unwrap()["statusLine"]["command"],
            format!("\"{}\" --yuzora-chatd --statusline", exe.display())
        );
        let settings = home.join(".claude/settings.json");
        std::fs::write(
            &settings,
            r#"{"statusLine":{"command":"custom"},"env":{"CLAUDE_CODE_AUTO_COMPACT_WINDOW":"428k"}}"#,
        )
        .unwrap();
        assert_eq!(claude_limit(&home), Some(428000));
        assert!(start("claude").is_none());
        std::fs::write(&settings, r#"{"env":{"CLAUDE_CODE_AUTO_COMPACT_WINDOW":"-100000"}}"#).unwrap();
        assert_eq!(claude_limit(&home), None);
        std::fs::write(home.join("repo/.claude/settings.local.json"), r#"{"statusLine":{"command":"project"}}"#)
            .unwrap();
        assert!(start("claude").is_none());
        let mut argv = vec!["agy".to_string(), "--settings".to_string(), "{}".to_string()];
        let original = argv.clone();
        context_indicator(&mut argv, &cwd);
        assert_eq!(argv, original);
        std::fs::remove_dir_all(root).unwrap();
    }
}
