//! What the composer offers: files for "@", commands for "/" and Codex skills for "$".

use crate::agent::Agent;
use crate::chat::clip;
use crate::host::{Look, Shape};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Instant;

const MAX_FILES: usize = 200_000;

pub struct Index {
    pub paths: Vec<String>,
    pub built: Instant,
}

/// Every file and folder under root that git doesn't ignore, relative, folders with a trailing "/".
pub fn index(root: &Path) -> Index {
    let mut paths = Vec::new();
    let walk = ignore::WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_exclude(true)
        .parents(true)
        .require_git(false)
        .max_depth(Some(32))
        .filter_entry(|e| e.file_name() != ".git")
        .build();
    for entry in walk.flatten() {
        if paths.len() >= MAX_FILES {
            break;
        }
        let Ok(rel) = entry.path().strip_prefix(root) else { continue };
        // Joined with "/" on every platform, as the chat writes paths (Windows' are "a\\b").
        let Some(parts) = rel.components().map(|c| c.as_os_str().to_str()).collect::<Option<Vec<_>>>() else {
            continue;
        };
        let rel = parts.join("/");
        if rel.is_empty() {
            continue;
        }
        let dir = entry.file_type().is_some_and(|t| t.is_dir());
        paths.push(if dir { format!("{rel}/") } else { rel });
    }
    Index { paths, built: Instant::now() }
}

/// A fuzzy match score: every query character in order; more for runs, word starts
/// and the file name. None when it doesn't match.
pub fn score(path: &str, q: &[char]) -> Option<i64> {
    if q.is_empty() {
        let depth = path.trim_end_matches('/').matches('/').count() as i64;
        return Some(-(depth * 100 + path.len() as i64));
    }
    let lower: Vec<char> = path.chars().flat_map(char::to_lowercase).collect();
    // A folder's name is before its trailing "/".
    let end = lower.len() - usize::from(path.ends_with('/'));
    let name_at = lower[..end].iter().rposition(|&c| c == '/').map_or(0, |i| i + 1);
    let mut s = 0i64;
    let mut qi = 0;
    let mut prev: Option<usize> = None;
    for (i, &c) in lower.iter().enumerate() {
        if qi == q.len() {
            break;
        }
        if c != q[qi] {
            continue;
        }
        s += 16;
        if prev == Some(i.wrapping_sub(1)) {
            s += 32;
        }
        if i == 0 || matches!(lower[i - 1], '/' | '_' | '-' | '.' | ' ') {
            s += 40;
        }
        if i >= name_at {
            s += 12;
        }
        prev = Some(i);
        qi += 1;
    }
    if qi < q.len() {
        return None;
    }
    let ql: String = q.iter().collect();
    let name: String = lower[name_at..].iter().collect();
    if name.starts_with(&ql) {
        s += 400;
    } else if name.contains(&ql) {
        s += 250;
    } else if lower.iter().collect::<String>().contains(&ql) {
        s += 120;
    }
    Some(s - lower.len() as i64)
}

pub fn search(paths: &[String], query: &str, n: usize) -> Vec<String> {
    let q: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let mut hits: Vec<(i64, &String)> = paths.iter().filter_map(|p| score(p, &q).map(|s| (s, p))).collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.len().cmp(&b.1.len())).then_with(|| a.1.cmp(b.1)));
    hits.into_iter().take(n).map(|(_, p)| p.clone()).collect()
}

type Cmd = (&'static str, &'static str, &'static str);

/// agy's own slash commands (1.6.2): name, what it does, what it takes.
// Names and descriptions adapted from AIPIXZ/herdr-chat-plus (MIT).
const AGY: &[Cmd] = &[
    ("model", "Choose the model and reasoning effort", "[model]"),
    ("context", "Check remaining context", ""),
    ("effort", "Set reasoning effort for the active model", "[low|medium|high|xhigh]"),
    ("permissions", "Choose how Antigravity asks before acting", ""),
    ("plan", "Switch to Plan mode or make a step-by-step plan", "[prompt]"),
    ("goal", "Work on a long task until the goal is reached", "<goal>"),
    ("boost", "Deep thinking, planning and verification", "[prompt]"),
    ("teamwork", "Coordinate a team of agents", "[prompt]"),
    ("grill-me", "Interview to settle design decisions", "[prompt]"),
    ("learn", "Keep a correction in rules or skills", "[instruction]"),
    ("browser", "Browse, search or use a web app", "[url|task]"),
    ("schedule", "Run an instruction on a schedule or timer", "[schedule]"),
    ("compact", "Summarize the conversation to free context", ""),
    ("clear", "Start a new conversation", ""),
    ("resume", "Resume an earlier conversation", "[id]"),
    ("fork", "Fork this conversation", ""),
    ("rewind", "Go back to an earlier step", ""),
    ("rename", "Rename this conversation", "[name]"),
    ("btw", "Ask a side question without interrupting", "[question]"),
    ("diff", "Uncommitted changes and per-turn diffs", ""),
    ("usage", "Token use this session", ""),
    ("config", "Antigravity settings", ""),
    ("skills", "Skills Antigravity can use", ""),
    ("mcp", "MCP servers", ""),
    ("hooks", "Lifecycle hooks", ""),
    ("plugin", "Installed plugins", ""),
    ("agents", "Agents Antigravity can use", ""),
    ("artifact", "Files this conversation made", ""),
    ("tasks", "Background tasks", ""),
    ("projects", "Projects and their folders", ""),
    ("changelog", "What each version changed", ""),
    ("theme", "Color theme", ""),
    ("add-dir", "Add a working folder", "<path>"),
    ("remote-control", "Control this session from elsewhere (off to disable)", "[off]"),
    ("copy", "Copy the last response", ""),
    ("help", "Every command", ""),
    ("logout", "Sign out", ""),
    ("exit", "Exit Antigravity", ""),
];

/// Claude Code's built-in commands (2.1.356).
const CLAUDE: &[Cmd] = &[
    ("help", "Help and every command", ""),
    ("clear", "Start a new conversation with empty context", ""),
    ("compact", "Summarize the conversation to free context", "[instructions]"),
    ("context", "What fills the context window", ""),
    ("cost", "Token use and cost of this session", ""),
    ("usage", "Plan usage limits", ""),
    ("model", "Choose the model", "[model]"),
    ("effort", "Set reasoning effort", "[low|medium|high|xhigh|max]"),
    ("permissions", "Allow and deny rules for tools", ""),
    ("resume", "Resume an earlier conversation", "[id]"),
    ("rewind", "Go back to an earlier point in the code or conversation", ""),
    ("review", "Review a pull request", "[pr]"),
    ("init", "Write a CLAUDE.md for this codebase", ""),
    ("memory", "Edit memory files (CLAUDE.md)", ""),
    ("mcp", "MCP servers", ""),
    ("agents", "Subagents", ""),
    ("hooks", "Hooks on tool events", ""),
    ("config", "Settings", ""),
    ("status", "Version, model, account and connection", ""),
    ("doctor", "Check the installation", ""),
    ("plugin", "Plugins and marketplaces", ""),
    ("reload-plugins", "Reload plugins", ""),
    ("reload-skills", "Reload skills", ""),
    ("skills", "Skills Claude can use", ""),
    ("tasks", "Background tasks", ""),
    ("theme", "Color theme", ""),
    ("output-style", "How Claude writes", "[style]"),
    ("fast", "Faster answers", "[on|off]"),
    ("advisor", "A second model to ask for advice", ""),
    ("sandbox", "Run commands in a sandbox", ""),
    ("diff", "Uncommitted changes and per-turn diffs", ""),
    ("copy", "Copy the last response", ""),
    ("rename", "Rename this session", "[name]"),
    ("color", "Color of this session", "[color]"),
    ("ide", "IDE integrations", ""),
    ("privacy-settings", "Privacy settings", ""),
    ("release-notes", "What each version changed", ""),
    ("add-dir", "Add a working folder", "<path>"),
    ("export", "Export the conversation", "[file]"),
    ("login", "Sign in or switch accounts", ""),
    ("logout", "Sign out", ""),
    ("exit", "Exit Claude Code", ""),
];

/// Codex's built-in commands (codex-cli 0.179.0).
const CODEX: &[Cmd] = &[
    ("model", "Choose the model and reasoning effort", ""),
    ("permissions", "Choose what Codex is allowed to do", ""),
    ("status", "Session configuration and token usage", ""),
    ("usage", "Account usage and limit resets", ""),
    ("init", "Create an AGENTS.md with instructions for Codex", ""),
    ("compact", "Summarize the conversation to free context", ""),
    ("new", "Start a new chat", ""),
    ("clear", "Clear the terminal and start a new chat", ""),
    ("resume", "Resume a saved chat", ""),
    ("fork", "Fork the current chat", ""),
    ("rename", "Rename the current thread", ""),
    ("diff", "Git diff, including untracked files", ""),
    ("mention", "Mention a file", ""),
    ("review", "Review the current changes and find issues", ""),
    ("goal", "Set or view the goal of a long task", "[goal]"),
    ("side", "Start a side conversation", ""),
    ("copy", "Copy the last response", ""),
    ("export", "Export the conversation as Markdown", ""),
    ("mcp", "MCP tools", ""),
    ("skills", "Skills", ""),
    ("hooks", "Lifecycle hooks", ""),
    ("plugins", "Browse plugins", ""),
    ("ps", "Background terminals", ""),
    ("config", "Codex preferences", ""),
    ("approve", "Approve what was just denied, once", ""),
    ("fast", "1.5x speed", ""),
    ("memories", "What Codex remembers", ""),
    ("subagents", "Agents Codex can start", ""),
    ("presets", "Saved models and permissions", ""),
    ("experimental", "Features still being tried out", ""),
    ("worktree", "Work in a Git worktree", ""),
    ("delete", "Delete this chat", ""),
    ("warnings", "Warnings since the start", ""),
    ("keymap", "Keyboard shortcuts", ""),
    ("theme", "Syntax highlighting theme", ""),
    ("title", "What the terminal title shows", ""),
    ("statusline", "What the status line shows", ""),
    ("tui", "How the terminal view is drawn", ""),
    ("pets", "A pet beside the input line", ""),
    ("feedback", "Send logs to the maintainers", ""),
    ("logout", "Log out of Codex", ""),
    ("quit", "Exit Codex", ""),
];

/// pi's built-in commands (pi 1.4.0, BUILTIN_SLASH_COMMANDS).
const PI: &[Cmd] = &[
    ("settings", "Open settings menu", ""),
    ("model", "Select model", "<provider/model>"),
    ("tree", "Navigate the session tree (switch branches)", ""),
    ("thinking", "Set thinking level", "<level>"),
    ("scoped-models", "Models for Ctrl+P cycling", ""),
    ("export", "Export session (HTML, or a .html/.jsonl path)", "[path]"),
    ("import", "Import and resume a session from a JSONL file", "<file>"),
    ("share", "Share the session", ""),
    ("bug", "Report a bug to the pi developers", "<description>"),
    ("copy", "Copy the last agent message", ""),
    ("name", "Set the session's display name", "<name>"),
    ("session", "Session info and stats", ""),
    ("changelog", "Changelog entries", ""),
    ("hotkeys", "Keyboard shortcuts", ""),
    ("fork", "Fork from an earlier user message", ""),
    ("clone", "Duplicate the session at this point", ""),
    ("trust", "Save the project trust decision", ""),
    ("login", "Configure provider authentication", "<provider>"),
    ("logout", "Remove provider authentication", ""),
    ("new", "Start a new session", ""),
    ("compact", "Compact the session context", ""),
    ("resume", "Resume a different session", ""),
    ("reload", "Reload keybindings, extensions, skills, prompts, themes and context files", ""),
    ("quit", "Quit pi", ""),
];

/// Where agy looks for skills, for a folder.
pub fn skill_roots(cwd: &Path, home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".gemini/config/skills"),
        cwd.join(".gemini/skills"),
        home.join(".gemini/antigravity-cli/skills"),
        home.join(".gemini/antigravity-cli/builtin/skills"),
        home.join(".gemini/skills"),
        cwd.join(".agents/skills"),
        cwd.join(".agent/skills"),
    ]
}

fn frontmatter(text: &str, key: &str) -> Option<String> {
    let body = text.strip_prefix("---")?;
    let end = body.find("\n---")?;
    body[..end].lines().find_map(|l| {
        let v = l.strip_prefix(key)?.strip_prefix(':')?.trim();
        Some(v.trim_matches(['"', '\'']).to_string())
    })
}

/// A skill (its SKILL.md's start) as /<prefix><name>.
fn skill(dir: &str, text: &str, prefix: &str, out: &mut Vec<Value>) {
    let name = frontmatter(text, "name").unwrap_or_else(|| dir.to_string());
    if name.is_empty() {
        return;
    }
    let desc = frontmatter(text, "description").unwrap_or_default();
    out.push(json!({"name": format!("{prefix}{name}"), "desc": clip(&desc, 140), "hint": "", "kind": "skill"}));
}

fn mention(name: &str) -> bool {
    name.len() <= 160
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || b"._:-".contains(&c))
}

/// Keep only labels from Codex's list. Never open a path in a transcript.
pub fn codex_catalog(text: &str) -> Option<Vec<Value>> {
    let mut lines = text.lines();
    lines.find(|line| line.trim() == "### Available skills")?;
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for line in lines.map(str::trim).take_while(|l| !l.starts_with(['#', '<'])) {
        let Some((name, rest)) = line.strip_prefix("- ").and_then(|s| s.split_once(": ")) else { continue };
        let Some((desc, file)) = rest.rsplit_once("(file: ") else { continue };
        if mention(name) && file.ends_with("SKILL.md)") && seen.insert(name) {
            out.push(json!({"name":name, "desc":clip(desc.trim(),140)}));
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Before the first turn, the rollout can still be empty. Resolve skills on
/// the terminal's own machine and prefer the nearest definition of a name.
pub fn codex_skills(cwd: &Path, home: &Path, look: &dyn Look, local: bool) -> Vec<Value> {
    let mut roots = vec![cwd.join(".agents/skills")];
    if local && let Some(repo) = cwd.ancestors().find(|d| d.join(".git").exists()) {
        for dir in cwd.ancestors().skip(1).take_while(|d| d.starts_with(repo)) {
            roots.push(dir.join(".agents/skills"));
        }
    }
    let codex = if local && home == crate::home() {
        std::env::var_os("CODEX_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
    } else {
        None
    }
    .unwrap_or_else(|| home.join(".codex"));
    roots.extend([home.join(".agents/skills"), codex.join("skills"), codex.join("skills/.system")]);
    if !crate::host::windows_path(&home.to_string_lossy()) {
        roots.push(PathBuf::from("/etc/codex/skills"));
    }
    let jobs: Vec<_> = roots.into_iter().map(|root| (Shape::Skill, root)).collect();
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (dir, text) in look.heads(&jobs).into_iter().flatten() {
        let name = frontmatter(&text, "name").unwrap_or(dir);
        if mention(&name) && seen.insert(name.clone()) {
            let desc = frontmatter(&text, "description").unwrap_or_default();
            out.push(json!({"name":name, "desc":clip(&desc,140)}));
        }
    }
    out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    out
}

/// A prompt template or custom command (its file's start) as /<prefix><stem>.
fn prompt(stem: &str, text: &str, prefix: &str, out: &mut Vec<Value>) {
    let desc = frontmatter(text, "description").unwrap_or_else(|| {
        let body = text.strip_prefix("---").and_then(|b| b.find("\n---").map(|i| &b[i + 4..])).unwrap_or(text);
        body.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or("").to_string()
    });
    let hint = frontmatter(text, "argument-hint").unwrap_or_default();
    out.push(json!({"name": format!("{prefix}{stem}"), "desc": clip(&desc, 140), "hint": hint, "kind": "command"}));
}

/// Claude Code plugins that are installed and turned on: (plugin name, install folder).
fn claude_plugins(cwd: &Path, home: &Path, look: &dyn Look) -> Vec<(String, PathBuf)> {
    let files = look.read_all(&[
        home.join(".claude/settings.json"),
        cwd.join(".claude/settings.json"),
        home.join(".claude/plugins/installed_plugins.json"),
    ]);
    let json = |i: usize| -> Value {
        files.get(i).cloned().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    };
    let settings = [json(0), json(1)];
    let installed = json(2);
    let Some(plugins) = installed["plugins"].as_object() else { return Vec::new() };
    plugins
        .iter()
        .filter(|(key, _)| settings.iter().any(|s| s["enabledPlugins"][key.as_str()] == true))
        .filter_map(|(key, installs)| {
            let path = installs.as_array()?.iter().find_map(|i| i["installPath"].as_str())?;
            Some((key.split('@').next().unwrap_or(key).to_string(), PathBuf::from(path)))
        })
        .collect()
}

/// What "/" offers: the agent's own commands, then its skills and custom commands by name,
/// read from the machine look sees (whose home is home).
pub fn commands(agent: Option<Agent>, cwd: &Path, home: &Path, look: &dyn Look) -> Vec<Value> {
    let builtins = match agent {
        Some(Agent::Claude) => CLAUDE,
        Some(Agent::Codex) => CODEX,
        Some(Agent::Pi) => PI,
        Some(Agent::Agy) | None => AGY,
    };
    let mut out: Vec<Value> =
        builtins.iter().map(|(n, d, h)| json!({"name": n, "desc": d, "hint": h, "kind": "command"})).collect();
    // Where to look, and the prefix each folder's names get; read in one go.
    let mut jobs: Vec<(Shape, PathBuf, String)> = Vec::new();
    let mut add = |shape, root: PathBuf, prefix: &str| jobs.push((shape, root, prefix.to_string()));
    match agent {
        Some(Agent::Agy) | None => {
            for root in skill_roots(cwd, home) {
                add(Shape::Skill, root, "");
            }
        }
        Some(Agent::Claude) => {
            add(Shape::Skill, home.join(".claude/skills"), "");
            add(Shape::Skill, cwd.join(".claude/skills"), "");
            add(Shape::Prompt, home.join(".claude/commands"), "");
            add(Shape::Prompt, cwd.join(".claude/commands"), "");
            for (plugin, dir) in claude_plugins(cwd, home, look) {
                add(Shape::Skill, dir.join("skills"), &format!("{plugin}:"));
                add(Shape::Prompt, dir.join("commands"), &format!("{plugin}:"));
            }
        }
        Some(Agent::Codex) => add(Shape::Prompt, home.join(".codex/prompts"), "prompts:"),
        Some(Agent::Pi) => {
            add(Shape::Prompt, home.join(".pi/agent/prompts"), "");
            add(Shape::Prompt, cwd.join(".pi/prompts"), "");
            add(Shape::Skill, home.join(".pi/agent/skills"), "skill:");
            add(Shape::Skill, cwd.join(".pi/skills"), "skill:");
        }
    }
    let shapes: Vec<(Shape, PathBuf)> = jobs.iter().map(|(s, r, _)| (*s, r.clone())).collect();
    let mut extra = Vec::new();
    for ((shape, _, prefix), found) in jobs.iter().zip(look.heads(&shapes)) {
        for (name, text) in found {
            match shape {
                Shape::Skill => skill(&name, &text, prefix, &mut extra),
                Shape::Prompt => prompt(&name, &text, prefix, &mut extra),
            }
        }
    }
    let mut seen: std::collections::HashSet<String> = builtins.iter().map(|(n, _, _)| n.to_string()).collect();
    extra.retain(|v| seen.insert(v["name"].as_str().unwrap_or("").to_string()));
    extra.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    out.extend(extra);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_name_beats_a_scattered_path_match() {
        let paths: Vec<String> = ["src/main.rs", "src/agy.rs", "docs/maintainers/agenda.md", "app/src/yuzora/mod.rs"]
            .map(String::from)
            .to_vec();
        assert_eq!(search(&paths, "main", 2)[0], "src/main.rs");
        assert_eq!(search(&paths, "agy", 1), ["src/agy.rs"]);
        assert!(search(&paths, "zzz", 5).is_empty());
    }

    #[test]
    fn an_empty_query_lists_the_shortest_paths_first() {
        let paths: Vec<String> = ["a/b/c.rs", "README.md", "src/"].map(String::from).to_vec();
        assert_eq!(search(&paths, "", 2), ["src/", "README.md"]);
    }

    #[test]
    fn the_index_skips_what_git_ignores() {
        let dir = std::env::temp_dir().join(format!("yzc-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("target/debug")).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join(".gitignore"), "target/\n").unwrap();
        std::fs::write(dir.join("src/lib.rs"), "").unwrap();
        std::fs::write(dir.join("target/debug/x"), "").unwrap();
        let mut paths = index(&dir).paths;
        paths.sort();
        assert_eq!(paths, [".gitignore", "src/", "src/lib.rs"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn skills_come_after_commands_and_read_their_frontmatter() {
        let home = std::env::temp_dir().join(format!("yzc-skills-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let s = home.join(".gemini/skills/review");
        std::fs::create_dir_all(&s).unwrap();
        std::fs::write(s.join("SKILL.md"), "---\nname: review\ndescription: \"Review a diff\"\n---\nbody").unwrap();
        let all = commands(None, &home.join("nowhere"), &home, &crate::host::LOCAL);
        let last = all.last().unwrap();
        assert_eq!(last["name"], "review");
        assert_eq!(last["desc"], "Review a diff");
        assert_eq!(last["kind"], "skill");
        assert_eq!(all[0]["name"], "model");
        let _ = std::fs::remove_dir_all(&home);
    }

    fn names(all: &[Value]) -> Vec<&str> {
        all.iter().filter_map(|v| v["name"].as_str()).collect()
    }

    #[test]
    fn dollar_skills_use_the_closest_project_and_system_but_not_parent_repos_or_prompts() {
        let dir = std::env::temp_dir().join(crate::random_hex(12));
        let home = dir.join("home");
        let repo = dir.join("outer/repo");
        let cwd = repo.join("src");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        for (root, name, label) in [
            (cwd.join(".agents/skills"), "model", "nearest"),
            (repo.join(".agents/skills"), "model", "shadowed"),
            (repo.join(".agents/skills"), "release", "project"),
            (dir.join("outer/.agents/skills"), "unrelated", "parent"),
            (home.join(".agents/skills"), "audit", "user"),
            (home.join(".codex/skills"), "audit", "legacy"),
            (home.join(".codex/skills/.system"), "install", "builtin"),
            (home.join(".codex/prompts"), "other", "prompt"),
        ] {
            let path = root.join(label);
            std::fs::create_dir_all(&path).unwrap();
            let file = format!("---\nname: {name}\ndescription: {label}\n---\n");
            std::fs::write(path.join("SKILL.md"), file).unwrap();
        }
        let all = codex_skills(&cwd, &home, &crate::host::LOCAL, true);
        let find = |name| all.iter().find(|v| v["name"] == name).unwrap()["desc"].as_str().unwrap();
        assert_eq!(find("model"), "nearest");
        assert_eq!(find("audit"), "user");
        assert_eq!(find("release"), "project");
        assert_eq!(find("install"), "builtin");
        assert!(!names(&all).contains(&"other") && !names(&all).contains(&"unrelated"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn each_agent_offers_its_own_commands_skills_and_prompts() {
        let home = std::env::temp_dir().join(format!("yzc-menus-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let put = |rel: &str, text: &str| {
            let p = home.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        put(".claude/skills/tidy/SKILL.md", "---\nname: tidy\ndescription: Tidy up\n---\n");
        put(".claude/commands/ship.md", "---\ndescription: Ship it\nargument-hint: [branch]\n---\nbody");
        put(".claude/plugins/cache/m/on/1.0/skills/scan/SKILL.md", "---\nname: scan\n---\n");
        put(".claude/plugins/cache/m/off/1.0/skills/hidden/SKILL.md", "---\nname: hidden\n---\n");
        let install =
            |v: &str| json!([{"scope": "user", "installPath": home.join(format!(".claude/plugins/cache/m/{v}/1.0"))}]);
        put(
            ".claude/plugins/installed_plugins.json",
            &json!({"version": 2, "plugins": {"on@m": install("on"), "off@m": install("off")}}).to_string(),
        );
        put(".claude/settings.json", &json!({"enabledPlugins": {"on@m": true, "off@m": false}}).to_string());
        put(".codex/prompts/fix.md", "# Fix the build\nsteps");
        put(".pi/agent/prompts/run-plan.md", "---\ndescription: Run the plan\n---\n");
        put(".pi/agent/skills/grill/SKILL.md", "---\nname: grill\ndescription: Ask hard questions\n---\n");
        let cwd = home.join("nowhere");

        let claude = commands(Some(Agent::Claude), &cwd, &home, &crate::host::LOCAL);
        let n = names(&claude);
        assert_eq!(n[0], "help");
        assert!(n.contains(&"usage") && n.contains(&"compact"));
        assert_eq!(n[n.len() - 3..], ["on:scan", "ship", "tidy"]);
        let ship = claude.iter().find(|v| v["name"] == "ship").unwrap();
        assert_eq!(
            (ship["desc"].as_str(), ship["hint"].as_str(), ship["kind"].as_str()),
            (Some("Ship it"), Some("[branch]"), Some("command"))
        );

        let codex = commands(Some(Agent::Codex), &cwd, &home, &crate::host::LOCAL);
        assert_eq!(names(&codex).last(), Some(&"prompts:fix"));
        assert_eq!(codex.last().unwrap()["desc"], "Fix the build");

        let pi = commands(Some(Agent::Pi), &cwd, &home, &crate::host::LOCAL);
        let n = names(&pi);
        assert!(n.contains(&"tree") && n.contains(&"quit"));
        assert_eq!(n[n.len() - 2..], ["run-plan", "skill:grill"]);
        let _ = std::fs::remove_dir_all(&home);
    }

    mod props {
        use super::*;
        use proptest::prelude::*;

        const PIECES: [&str; 12] = ["a", "B", "/", "_", ".", "-", " ", "İ", "全形", "🙂", "src/", "Main"];

        fn text(n: usize) -> impl Strategy<Value = String> {
            prop::collection::vec(prop::sample::select(&PIECES[..]), 0..n).prop_map(|p| p.concat())
        }

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(4000))]

            /// Every path found has the query's characters in order (any case), and no more
            /// than asked for come back.
            #[test]
            fn found_paths_hold_the_query_in_order(paths in prop::collection::vec(text(8), 0..12), q in text(3), n in 0usize..6) {
                let found = search(&paths, &q, n);
                prop_assert!(found.len() <= n);
                let want: Vec<char> = q.chars().flat_map(char::to_lowercase).collect();
                for p in &found {
                    let mut rest = p.chars().flat_map(char::to_lowercase);
                    prop_assert!(want.iter().all(|c| rest.any(|x| x == *c)), "{:?} for {:?}", p, q);
                }
            }
        }
    }
}
