//! What an agent's screen shows that its transcript doesn't: whether it is at work (the
//! line it animates while it works), a menu waiting for an answer, a panel it opened
//! (/usage, /status) and how full its footer says the context is. Read from the rows
//! herdr-core returns, for agy, Claude Code, Codex and pi alike.

use serde_json::{Value, json};

mod picker;
#[cfg(test)]
mod picker_tests;

const SPINNER: &str = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏⣾⣽⣻⢿⡿⣟⣯⣷";
/// Claude Code's spinner glyphs; it keeps one on its last line after a turn too ("✻ Brewed for 4s").
const STARS: &str = "✻✳✢✶✽·*";
const MAX_PANEL: usize = 60;
/// The most options a question card shows: 1–9 answer them.
const MAX_ANSWERS: usize = 9;

fn is_rule(l: &str) -> bool {
    l.trim_start().chars().take_while(|&c| c == '─' || c == '━' || c == '▔').count() >= 10
}

/// Whether a line starts with one of glyphs and a space.
fn led_by(l: &str, glyphs: &str) -> bool {
    let mut c = l.chars();
    c.next().is_some_and(|f| glyphs.contains(f)) && c.as_str().starts_with(char::is_whitespace)
}

fn screen_lines(screen: &str) -> Vec<&str> {
    screen.lines().filter(|l| !l.starts_with("[hc]")).collect()
}

/// What starts an input line, or a menu's selected option.
const MARKS: [char; 3] = ['>', '❯', '›'];

/// Where the input box starts, near the bottom: a rule over a "> " / "❯ " line (agy,
/// Claude Code), a "›" line that isn't a numbered choice (Codex), or the upper of the
/// last two rules (pi). The screen's end when none is there, as while a menu replaces it.
fn input_box(lines: &[&str]) -> usize {
    let n = lines.len();
    let near = |k: usize| n.saturating_sub(k)..n;
    if let Some(i) =
        near(14).rev().find(|&i| i + 1 < n && is_rule(lines[i]) && lines[i + 1].trim_start().starts_with(MARKS))
    {
        return i;
    }
    if let Some(i) = near(8).rev().find(|&i| {
        let Some(rest) = lines[i].trim_start().strip_prefix('›') else { return false };
        strip_number(rest) == rest.trim_start()
    }) {
        return i;
    }
    let rules: Vec<usize> = near(14).filter(|&i| is_rule(lines[i])).collect();
    if rules.len() >= 2 { rules[rules.len() - 2] } else { n }
}

/// A path pasted separately becomes an attachment in the CLI's own editor.
/// Only count markers in that editor (agy puts the count directly above it).
pub fn images(screen: &str) -> usize {
    let lines = screen_lines(screen);
    let top = input_box(&lines);
    if let Some(row) = top.checked_sub(1).and_then(|i| lines.get(i))
        && let Some((_, text)) = row.split_once("📎 ")
        && let Some((count, _)) = text.split_once(" media attached")
    {
        return count.trim().parse::<usize>().unwrap_or(0).min(100);
    }
    lines[top..].iter().map(|l| l.to_ascii_lowercase().matches("[image #").count()).sum()
}

/// Whether a line is the one an agent animates while it works.
fn animates(l: &str) -> bool {
    // pi draws it inside a rule: "── ⠋ Working ───".
    let t = l.trim().trim_matches(|c| c == '─' || c == '━').trim();
    // "✻ Brewing… (3s)" works; "✻ Brewed for 4s · done 11:09 PM" is a turn that ended.
    if led_by(t, SPINNER) || (led_by(t, STARS) && t.contains('…')) || t.contains("esc to interrupt") {
        return true;
    }
    // Claude Code's tool line: "  Running curl to fetch the page · 9s".
    let Some((head, tail)) = t.rsplit_once(" · ") else { return false };
    let secs = tail.strip_suffix('s').unwrap_or("");
    let timed = !secs.is_empty() && secs.split(['m', 'h', ' ']).all(|p| p.chars().all(|c| c.is_ascii_digit()));
    timed && l.starts_with("  ") && !head.is_empty()
}

/// Whether the agent is at work. Only the lines just over the input box count;
/// a spinner higher up is history.
pub fn working(screen: &str) -> bool {
    let lines = screen_lines(screen);
    let end = input_box(&lines);
    lines[..end].iter().rev().filter(|l| !l.trim().is_empty() && !is_rule(l)).take(4).any(|l| animates(l))
}

fn closes(l: &str) -> bool {
    let t = l.to_lowercase();
    t.contains("esc close")
        || t.contains("esc to close")
        || t.contains("esc to go back")
        // Claude Code's /config while its search box holds text: "↓ to navigate · … · esc to clear".
        || (t.contains("esc to clear") && t.contains("to navigate"))
}

/// A panel the agent opened (/usage, /status, /config, …): {lines, hint}. It ends in a key
/// hint that names Esc to close it; it starts after a rule or a run of empty lines.
pub fn panel(screen: &str) -> Value {
    let lines = screen_lines(screen);
    let filled: Vec<usize> = (0..lines.len()).filter(|&i| !lines[i].trim().is_empty()).collect();
    let Some(&hint_at) = filled.iter().rev().take(6).find(|&&i| closes(lines[i])) else { return Value::Null };
    panel_at(&lines, hint_at)
}

/// What the screen shows over the input box: (a question, a panel), at most one of them.
/// A menu Esc closes (/config, /usage) is a panel, not a question: its options are
/// settings, not answers. So is a menu longer than 1–9 can answer (a session picker):
/// it shows as the screen does, with the keys to move in it.
pub fn live(screen: &str) -> (Value, Value) {
    if (screen.contains("Choose how you want to use Codex") && screen.contains("Sign in with"))
        || screen.trim_end().lines().next_back().is_some_and(|l| l.trim() == "Not logged in · run /login")
        || screen
            .lines()
            .any(|l| matches!(l.trim(), "Select login method:" | "Select login method" | "Choose a login method"))
    {
        return (Value::Null, json!({"auth":true}));
    }
    if let Some(picker) = picker::read(screen) {
        return (picker, Value::Null);
    }
    if screen.contains("No matching models") && screen.contains("Ctrl+S to set as default") {
        return (Value::Null, json!({"lines":["No matching models"],"hint":"Esc to close"}));
    }
    let shown = panel(screen);
    if !shown.is_null() {
        if let Some((remaining, _)) = context(screen) {
            return (Value::Null, json!({"remaining": remaining}));
        }
        return (Value::Null, shown);
    }
    let asked = prompt(screen);
    if asked["options"].as_array().is_none_or(|o| o.len() <= MAX_ANSWERS) {
        return (asked, Value::Null);
    }
    let lines = screen_lines(screen);
    let end = input_box(&lines);
    let filled: Vec<usize> = (0..end).filter(|&i| !lines[i].trim().is_empty()).collect();
    match filled.iter().rev().take(4).find(|&&i| hint(lines[i])) {
        Some(&hint_at) => (Value::Null, panel_at(&lines, hint_at)),
        None => (asked, Value::Null),
    }
}

/// The panel whose key hint is on line hint_at: the lines over it, up to a rule or a run of
/// empty lines.
fn panel_at(lines: &[&str], hint_at: usize) -> Value {
    let mut top = hint_at;
    let mut blank = 0;
    while top > 0 && hint_at - top < MAX_PANEL {
        let l = lines[top - 1];
        if is_rule(l) {
            break;
        }
        blank = if l.trim().is_empty() { blank + 1 } else { 0 };
        if blank >= 3 {
            break;
        }
        top -= 1;
    }
    let body: Vec<String> = lines[top..hint_at].iter().map(|l| l.trim_end().to_string()).collect();
    let first = body.iter().position(|l| !l.trim().is_empty()).unwrap_or(body.len());
    let last = body.iter().rposition(|l| !l.trim().is_empty()).map_or(first, |i| i + 1);
    let indent = body[first..last].iter().filter(|l| !l.trim().is_empty()).map(|l| depth(l)).min().unwrap_or(0);
    let shown: Vec<String> = body[first..last].iter().map(|l| l.chars().skip(indent).collect()).collect();
    if shown.is_empty() {
        return Value::Null;
    }
    json!({"lines": shown, "hint": lines[hint_at].trim()})
}

// Claude reserves an auto-compact buffer, so prefer the reported free space
// over subtracting tokens from a presumed model limit. agy uses a scrollable
// panel. Never read an unrelated percentage in a reply or the plan quota.
fn context(screen: &str) -> Option<(f64, f64)> {
    let block = if let Some((_, rest)) = screen.rsplit_once("└ Context Usage") {
        rest.lines().any(closes).then_some(rest)?
    } else {
        let (_, rest) = screen.rsplit_once("❯ /context")?;
        let block = rest.split("──────────").next()?;
        if !block.contains("Context usage") || block.contains("\n❯ ") {
            return None;
        }
        block
    };
    let limit = block.split_whitespace().find_map(|token| {
        let (used, win) = token.split_once('/')?;
        if used != "0" {
            number(used)?;
        }
        number(win)
    })?;
    let free = block.lines().find_map(|l| l.split_once("Free space:").map(|(_, rest)| rest))?;
    let pct = free.rsplit_once('(')?.1.split_once('%')?.0.trim().parse::<f64>().ok()?;
    (0.0..=100.0).contains(&pct).then_some((pct, limit))
}

fn number(s: &str) -> Option<f64> {
    let (num, mul) = match s.chars().last()? {
        'k' | 'K' => (&s[..s.len() - 1], 1e3),
        'm' | 'M' => (&s[..s.len() - 1], 1e6),
        _ => (s, 1.0),
    };
    num.parse::<f64>().ok().map(|v| v * mul).filter(|v| v.is_finite() && *v > 0.0)
}

/// The context window as the agent's own footer shows it: {ctxPct, win}.
/// pi: "6.7%/400k (auto)". Codex: "451K window · Context 100% left · weekly 0% left".
pub fn usage(screen: &str) -> Value {
    let lines = screen_lines(screen);
    let mut out = serde_json::Map::new();
    // Footers only: the input box and the rows under it, so a percentage in a reply never reads as one.
    let footer = &lines[input_box(&lines)..];
    let l = footer[footer.len().saturating_sub(7)..].iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
    for tok in l.split_whitespace() {
        if let Some((p, w)) = tok.split_once("%/")
            && let (Ok(p), Some(w)) = (p.parse::<f64>(), number(w))
            && p.is_finite()
            && p >= 0.0
        {
            out.insert("ctxPct".into(), json!(p));
            out.insert("win".into(), json!(w));
        }
    }
    if l.contains(" window · ") && l.contains("% left") {
        for part in l.split('·').map(str::trim) {
            if let Some(w) = part.strip_suffix(" window").and_then(|w| w.split_whitespace().last()).and_then(number) {
                out.insert("win".into(), json!(w));
            } else if let Some(left) = part.strip_prefix("Context ").and_then(|p| p.strip_suffix("% left"))
                && let Ok(pct) = left.trim().parse::<f64>()
                && (0.0..=100.0).contains(&pct)
            {
                out.insert("ctxPct".into(), json!(100.0 - pct));
            }
        }
    }
    if out.is_empty() { Value::Null } else { Value::Object(out) }
}

fn percentage(s: &str) -> Option<f64> {
    let pct = s.strip_suffix('%')?.parse::<f64>().ok()?;
    (0.0..=100.0).contains(&pct).then_some(pct)
}

/// agy draws *used* context inside the lower prompt divider. Claude status
/// lines may instead show remaining context beside separate 5h and 7d quotas.
/// Ignore the answer, the prompt itself and unlabelled percentages.
fn status_context(lines: &[&str]) -> Option<(f64, Option<f64>)> {
    let divider = lines.iter().rposition(|line| is_rule(line))?;
    if divider == 0 || !is_rule(lines.first()?) {
        return None;
    }
    if let Some((_, tail)) = lines[divider].rsplit_once(" ctx ")
        && let Some(used) = tail.split_whitespace().next().and_then(percentage)
    {
        return Some((100.0 - used, None));
    }
    for part in lines[divider + 1..].iter().flat_map(|line| line.split('·')).map(str::trim) {
        if let Some(rest) = part.strip_prefix("◕ ")
            && let Some(token) = rest.split_whitespace().next_back()
        {
            let (pct, limit) = token.split_once('|').unwrap_or((token, ""));
            if let Some(left) = percentage(pct) {
                return Some((left, number(limit)));
            }
        }
        let lower = part.to_ascii_lowercase();
        let mut words = lower.split_whitespace();
        let label = |s: &str| matches!(s.trim_end_matches(':'), "context" | "ctx");
        if let (Some(a), Some(b), Some(direction)) = (words.next(), words.next(), words.next()) {
            let pct = if label(a) {
                percentage(b)
            } else if label(b) {
                percentage(a)
            } else {
                None
            };
            if let Some(pct) = pct {
                match direction {
                    "left" | "remaining" => return Some((pct, None)),
                    "used" => return Some((100.0 - pct, None)),
                    _ => {}
                }
            }
        }
    }
    None
}

/// A model change can update the footer before it reaches the transcript.
/// Read only labelled footer fields. In particular the account quota and
/// context window on the same line are different numbers.
pub fn footer(screen: &str) -> Value {
    let lines = screen_lines(screen);
    let mut info = usage(screen);
    let usage = context(screen);
    if let Some((remaining, win)) = usage {
        info["remaining"] = json!(remaining);
        info["win"] = json!(win);
    } else if let Some((left, win)) = status_context(&lines[input_box(&lines)..]) {
        info["statusLeft"] = json!(left);
        if let Some(win) = win {
            info["win"] = json!(win);
        }
    }
    let levels = ["off", "none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra", "persistent"];
    let start = if usage.is_some() { lines.len().saturating_sub(6) } else { input_box(&lines) };
    for line in lines[start..].iter().rev().take(6) {
        let line = line.trim();
        let (model, effort) = if let Some(name) = line.strip_prefix("✦ ") {
            (name.split('·').next().unwrap_or_default().trim(), "")
        } else if let Some((prefix, _)) = line.split_once(" window · ") {
            let head = prefix.split('·').next().unwrap_or_default();
            let mut words = head.split_whitespace();
            (words.next().unwrap_or_default(), words.next().unwrap_or_default())
        } else if line.contains("%/")
            && let Some((name, level)) = line.rsplit_once(" • ")
        {
            (name.split_whitespace().next_back().unwrap_or_default(), level.trim())
        } else if let Some((left, level)) = line.rsplit_once(" · ")
            && let Some((mode, name)) = left.rsplit_once(" · ")
            && ["plan", "auto", "accept edits", "accept-edits", "normal"].iter().any(|m| mode.ends_with(m))
        {
            (name.trim(), level.trim())
        } else {
            continue;
        };
        if !model.is_empty() && model.len() <= 80 {
            info["model"] = json!(model);
        }
        if let Some(level) = levels.iter().find(|&&s| s == effort || effort.len() >= 4 && s.starts_with(effort)) {
            info["effort"] = json!(level);
        }
        break;
    }
    info
}

/// The menu can cover the footer. Carry a queried limit and remaining
/// share back to the same model until a turn or a model switch changes it.
pub fn keep_context(mut next: Value, last: &Value) -> Value {
    if next.is_null() {
        return last.clone();
    }
    if (!next["remaining"].is_null() || !next["statusLeft"].is_null()) && next["model"].is_null() {
        for key in ["model", "effort"] {
            if let Some(v) = last.get(key) {
                next[key] = v.clone();
            }
        }
    }
    if last["model"].is_null() || next["model"] == last["model"] {
        for key in ["win", "remaining", "statusLeft"] {
            if next[key].is_null() && !last[key].is_null() {
                next[key] = last[key].clone();
            }
        }
    }
    next
}

fn hint(l: &str) -> bool {
    // A status line can name any step, "Waiting for CI to confirm…" too.
    if animates(l) {
        return false;
    }
    let t = l.to_lowercase();
    [
        "enter to",
        "esc to cancel",
        "esc to exit",
        "esc to go back",
        "↑/↓",
        "↑↓",
        "to navigate",
        "to select",
        "to confirm",
    ]
    .iter()
    .any(|h| t.contains(h))
}

/// Box sides become spaces, so a menu drawn in a box lines up like one that isn't.
fn unbox(l: &str) -> String {
    l.replace('│', " ").trim_end().to_string()
}

fn depth(l: &str) -> usize {
    l.chars().take_while(|c| c.is_whitespace()).count()
}

/// The column where the text after a selection marker ("❯ 1. Allow") starts, and that text.
fn marked(l: &str) -> Option<(usize, &str)> {
    let t = l.trim_start();
    let c = t.chars().next()?;
    if !MARKS.contains(&c) {
        return None;
    }
    let rest = &t[c.len_utf8()..];
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let text = rest.trim_start();
    Some((l.chars().count() - text.chars().count(), text))
}

pub(crate) fn strip_number(s: &str) -> &str {
    let t = s.trim_start();
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        let after = &t[digits..];
        if let Some(r) = after.strip_prefix('.').or_else(|| after.strip_prefix(')'))
            && r.starts_with(' ')
        {
            return r.trim_start();
        }
    }
    t
}

/// A menu at the bottom of the screen: {q, options, sel}. Only when a key hint
/// ("Enter to confirm · Esc to cancel") is under it, so a quoted list in a reply
/// never reads as a question.
pub fn prompt(screen: &str) -> Value {
    let raw = screen_lines(screen);
    let end = input_box(&raw);
    let lines: Vec<String> = raw[..end].iter().map(|l| unbox(l)).collect();
    let filled: Vec<usize> = (0..lines.len()).filter(|&i| !lines[i].trim().is_empty()).collect();
    let Some(&hint_at) = filled.iter().rev().take(4).find(|&&i| hint(&lines[i])) else { return Value::Null };
    let Some(at) = (0..hint_at).rev().find(|&i| marked(&lines[i]).is_some() && !hint(&lines[i])) else {
        return Value::Null;
    };
    if at > 0 && is_rule(&lines[at - 1]) {
        return Value::Null;
    }
    let (indent, _) = marked(&lines[at]).unwrap();
    let is_option =
        |l: &str| marked(l).is_some() || (!l.trim().is_empty() && depth(l) == indent && !hint(l) && !is_rule(l));
    let continues = |l: &str| !l.trim().is_empty() && depth(l) > indent && !hint(l) && !is_rule(l);
    let mut first = at;
    while first > 0 && (is_option(&lines[first - 1]) || continues(&lines[first - 1])) {
        first -= 1;
    }
    while first < at && !is_option(&lines[first]) {
        first += 1;
    }
    let mut last = at;
    while last + 1 < hint_at && (is_option(&lines[last + 1]) || continues(&lines[last + 1])) {
        last += 1;
    }
    let mut options: Vec<String> = Vec::new();
    let mut sel = 0;
    for (i, l) in lines.iter().enumerate().take(last + 1).skip(first) {
        let text = strip_number(marked(l).map_or(l.trim(), |(_, t)| t)).trim();
        if !is_option(l) {
            if let Some(o) = options.last_mut() {
                o.push(' ');
                o.push_str(text);
            }
            continue;
        }
        if i == at {
            sel = options.len();
        }
        options.push(text.to_string());
    }
    if options.len() < 2 {
        return Value::Null;
    }
    let box_top = |l: &str| l.trim_start().starts_with(['╭', '┌']);
    let mut top = first;
    while top > 0 && first - top < 8 && !is_rule(&lines[top - 1]) && !box_top(&lines[top - 1]) {
        top -= 1;
    }
    let question: Vec<&str> = lines[top..first].iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    json!({"q": question.join("\n"), "options": options, "sel": sel})
}

#[cfg(test)]
mod tests {
    use super::*;

    const AGY_WORKING: &str = "\
> fix the tests
  in app/

▸ Thought for 3s
● Read src/main.rs
⠹ Thinking (3s · esc to interrupt)
● Ran cargo test
I found the failing assertion.
⠹ Editing src/parser.rs (esc to interrupt)
──────────────────────────────────────────
> 
──────────────────────────────────────────
  ? for shortcuts";

    #[test]
    fn agy_works_while_a_spinner_is_over_its_input_box() {
        assert!(working(AGY_WORKING));
    }

    #[test]
    fn a_spinner_above_later_lines_is_history() {
        assert!(!working("> go\n⠹ Thinking (1s)\n● Read a.rs\nDone reading.\nmore\nand more\nlast line\n"));
    }

    #[test]
    fn pi_s_spinner_is_drawn_inside_a_rule() {
        let screen = "\
 Running exact command with bash
── ⠋ Working ──────────────────────────────
──────────────────────────────────────────
 
──────────────────────────────────────────
~/proj (main)                    Prompts 1
6.7%/400k (auto)              gpt-6 • medium";
        assert!(working(screen));
        let u = usage(screen);
        assert_eq!(u["ctxPct"], 6.7);
        assert_eq!(u["win"], 400000.0);
    }

    #[test]
    fn claude_works_while_its_star_or_a_timed_tool_line_shows() {
        let base = "❯ run it\n⏺ Running curl to fetch the page\n";
        let tool = format!(
            "{base}  Running curl to fetch the page · 9s\n  ⎿  $ curl -sI x\n──────────────\n❯ \n──────────────\n  footer"
        );
        assert!(working(&tool));
        let think = "❯ run it\n✻ Brewing… (3s · esc to interrupt)\n──────────────\n❯ \n──────────────\n  footer";
        assert!(working(think));
        let done =
            "❯ run it\n⏺ HTTP/2 200\n✻ Brewed for 4s · done 11:09 PM\n──────────────\n❯ \n──────────────\n  footer";
        assert!(!working(done));
    }

    #[test]
    fn codex_s_input_line_and_footer() {
        let screen = "\
› Run the shell command
• Working (3s • esc to interrupt)
› Ask Codex to do anything
  GPT-6.2 xhigh · 451K window · Context 88% left · 5h 70% left · weekly 0% left
  ← for agents · ? for shortcuts";
        assert!(working(screen));
        let u = usage(screen);
        assert_eq!(u["win"], 451000.0);
        assert_eq!(u["ctxPct"], 12.0);
        assert_eq!(u.as_object().map(|o| o.len()), Some(2), "only the context window");
    }

    #[test]
    fn a_percentage_in_a_reply_is_not_usage() {
        let screen = "● Done\nCoverage went from 50%/100 to 80%/100.\nline\nline\nline\nline\nline\nline";
        assert_eq!(usage(screen), Value::Null);
    }

    #[test]
    fn agy_s_usage_panel_under_its_input_box() {
        let screen = "\
──────────────────────────────────────────
>
──────────────────────────────────────────
└ Models & Quota
  GEMINI MODELS
  Weekly Limit Remaining
    [███░░░] 23.69%
    Refreshes in 4d 10h
  ↑/↓ Scroll · pgup/pgdown Page · esc Close
";
        let p = panel(screen);
        assert_eq!(p["lines"][0], "└ Models & Quota");
        assert_eq!(p["lines"][3], "    [███░░░] 23.69%");
        assert_eq!(p["hint"], "↑/↓ Scroll · pgup/pgdown Page · esc Close");
    }

    #[test]
    fn claude_s_panel_starts_under_its_bar_and_codex_s_after_blank_rows() {
        let claude = "⚠ note\n▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔\n  Settings  Usage\n\n  Current week\n  44% used\n\n  ←/→ to switch · Esc to close";
        assert_eq!(panel(claude)["lines"], json!(["Settings  Usage", "", "Current week", "44% used"]));
        let codex = "  >_ OpenAI Codex\n\n\n\n\n  >_ Session status\n\n  Model: x\n  ←/→ tabs · esc close";
        assert_eq!(panel(codex)["lines"], json!([">_ Session status", "", "Model: x"]));
        assert_eq!(panel(AGY_WORKING), Value::Null);
    }

    const MENU: &str = "\
● Ran cargo test
╭──────────────────────────────────────╮
│ Allow command?                        │
│ rm -rf target                         │
│                                       │
│ ❯ 1. Allow once                       │
│   2. Allow always                     │
│   3. Deny                             │
╰──────────────────────────────────────╯
  Enter to confirm · Esc to cancel";

    #[test]
    fn a_menu_with_a_key_hint_is_a_prompt() {
        let v = prompt(MENU);
        assert_eq!(v["options"], json!(["Allow once", "Allow always", "Deny"]));
        assert_eq!(v["sel"], 0);
        assert_eq!(v["q"], "Allow command?\nrm -rf target");
    }

    #[test]
    fn claude_s_approval_replaces_its_input_box() {
        let screen = "\
❯ Run the shell command
  Running curl · 9s
────────────────────────────────
 Bash command
 curl -sI https://example.com
 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again
   3. No
 Tab to amend · Esc to cancel";
        let v = prompt(screen);
        assert_eq!(v["options"], json!(["Yes", "Yes, and don't ask again", "No"]));
        assert_eq!(panel(screen), Value::Null);
    }

    #[test]
    fn a_list_in_a_reply_is_not_a_prompt() {
        assert_eq!(prompt("Options:\n> 1. one\n  2. two\nThat's all."), Value::Null);
        assert_eq!(prompt(AGY_WORKING), Value::Null);
    }

    /// Claude Code's /config (v2.1), as a 38-row terminal shows it.
    fn claude_config(selected: &str, hint: &str) -> String {
        let rows = ["Time format                                 auto ›", "Default permission mode                     Bypass Permissions",
            "Worktree base ref                           fresh", "Use auto mode during plan                   on",
            "Respect .gitignore in file picker           off", "Skip the /copy picker                       off",
            "Copy on select                              on", "Auto-scroll                                 on",
            "Open agents view by default                 off", "Theme                                       Dark mode ›",
            "Language                                    繁體中文 ›", "Model                                       opus ›"];
        let list: String = rows
            .iter()
            .map(|r| if r.starts_with(selected) { format!("  ❯ {r}\n") } else { format!("    {r}\n") })
            .collect();
        format!(
            "✻ Cooked for 2s · done 1:45 PM\n▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔\n  Settings  Status   Config   Usage   Stats\n  ⌕ Search settings…\n    ↑ 20 more\n{list}    ↓ 22 more\n  {hint}"
        )
    }

    /// Bug: /config's list of settings read as a question with 50 answers, so the chat showed
    /// a card taller than the window, each setting a numbered answer. It is a panel.
    #[test]
    fn claude_s_config_is_a_panel_not_a_question() {
        for hint in [
            "↓ to navigate · ↑ to switch tabs · esc to go back",
            "↑/↓ to navigate · / to search · enter to open · esc to close",
            "↓ to navigate · ↑ to switch tabs · esc to clear",
        ] {
            let screen = claude_config("Theme", hint);
            let (asked, shown) = live(&screen);
            assert_eq!(asked, Value::Null, "{hint}");
            assert_eq!(shown["hint"], hint);
            let lines = shown["lines"].as_array().unwrap();
            assert_eq!(lines[0], "Settings  Status   Config   Usage   Stats");
            assert!(lines.iter().any(|l| l.as_str().unwrap().starts_with("❯ Theme")), "{lines:?}");
        }
    }

    #[test]
    fn a_menu_longer_than_the_digits_is_a_panel() {
        let options: String = (1..=12).map(|i| format!(" {} {i}. session {i}\n", if i == 3 { "❯" } else { " " })).collect();
        let screen = format!("❯ run it\n──────────────\n Resume a session\n{options} Enter to select · Esc to cancel");
        let (asked, shown) = live(&screen);
        assert_eq!(asked, Value::Null);
        assert_eq!(shown["hint"], "Enter to select · Esc to cancel");
        assert_eq!(shown["lines"][0], "Resume a session");
        assert_eq!(shown["lines"].as_array().map(Vec::len), Some(13));
        // Up to nine, it is a question 1–9 answer.
        let (asked, shown) = live(MENU);
        assert_eq!(asked["options"], json!(["Allow once", "Allow always", "Deny"]));
        assert_eq!(shown, Value::Null);
    }

    #[test]
    fn a_percentage_in_a_reply_just_over_the_input_box_is_not_usage() {
        let screen = "\
● Done
Coverage went from 50%/100 to 80%/100.
──────────────────────────────────────────
> 
──────────────────────────────────────────
  ? for shortcuts";
        assert_eq!(usage(screen), Value::Null);
    }

    mod props {
        use super::*;
        use proptest::prelude::*;

        const PIECES: [&str; 44] = [
            "──────────────",
            "▔▔▔▔▔▔▔▔▔▔▔▔",
            "❯ ",
            "› ",
            "> ",
            "1. ",
            "2) ",
            "10. ",
            "esc to interrupt",
            "Esc to cancel",
            "Enter to confirm",
            "esc close",
            "Esc to go back",
            "↑/↓",
            "⠋ ",
            "✻ ",
            "Working…",
            "(",
            ")",
            " · ",
            "9s",
            "6.7%/400k",
            "NaN%/1k",
            "-5%/2M",
            "%/",
            "k",
            "451K window · Context 88% left",
            "Context 120% left",
            " window · ",
            "│",
            "╭",
            "\n",
            "\n",
            "\n",
            "  ",
            " ",
            "a",
            "全形",
            "🙂",
            "\t",
            "\u{7}",
            "\r",
            "[hc]",
            "e\u{301}",
        ];

        fn screen() -> impl Strategy<Value = String> {
            prop::collection::vec(prop::sample::select(&PIECES[..]), 0..60).prop_map(|p| p.concat())
        }

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(20_000))]

            /// Any screen reads without a panic, and what it reads is in range: a share of the
            /// context that is a number from 0, a window above 0, a selected option that is one
            /// of the options.
            #[test]
            fn any_screen_reads_in_range(s in screen()) {
                let _ = crate::screen::working(&s);
                let _ = panel(&s);
                let u = usage(&s);
                if let Some(p) = u.get("ctxPct") {
                    let p = p.as_f64();
                    prop_assert!(p.is_some_and(|p| p.is_finite() && p >= 0.0), "ctxPct {:?}", u);
                }
                if let Some(w) = u.get("win") {
                    prop_assert!(w.as_f64().is_some_and(|w| w.is_finite() && w > 0.0), "win {:?}", u);
                }
                let p = prompt(&s);
                if !p.is_null() {
                    let n = p["options"].as_array().map_or(0, Vec::len);
                    prop_assert!(n >= 2 && p["sel"].as_u64().is_some_and(|i| (i as usize) < n), "{:?}", p);
                }
            }
        }
    }
}

/// Property tests: each guards a bug the screen reader once had. A screen is built from
/// the bottom each agent draws (input box, footer), status lines in each agent's form,
/// and prose that is never a key hint, a status, a rule or a footer.
#[cfg(test)]
mod props {
    use super::*;
    use proptest::collection::vec;
    use proptest::prelude::*;
    use proptest::sample::select;

    const RULE: &str = "──────────────────────────────────────────";
    /// What replies are made of.
    const PROSE: &str = "the build passes now parser tests file all good coverage went up changed two lines in app/ done see below next fixed it and cargo src/main.rs is ok I";
    /// What steps are made of; no word of it is in PROSE.
    const STEP: &str = "Editing Reading Thinking Running Searching Writing parser.rs config docs";
    const SPIN: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    /// Words a step can share with a menu's key hint ("Waiting for CI to confirm").
    const HINTISH: &[&str] = &["to confirm", "to select", "to navigate", "enter to"];

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Face {
        Agy,
        Claude,
        Codex,
        Pi,
    }

    fn face() -> impl Strategy<Value = Face> {
        select(vec![Face::Agy, Face::Claude, Face::Codex, Face::Pi])
    }

    /// Bug: Claude's "✻ …", Codex's "• …" and pi's "── ⠋ … ──" status lines read as a key hint
    /// when the step named one, so a list in the reply over it turned into a question.
    #[test]
    fn a_status_line_naming_a_key_is_not_a_key_hint() {
        for (f, line) in [
            (Face::Claude, "✻ Waiting for CI to confirm… (3s · esc to interrupt)"),
            (Face::Codex, "• Waiting for CI to confirm (3s • esc to interrupt)"),
            (Face::Pi, "── ⠋ Waiting for CI to confirm ──────"),
        ] {
            let screen = format!("> 1. alpha\n  2. beta\n{line}\n{}", bottom(f));
            assert_eq!(prompt(&screen), Value::Null, "{line}");
        }
    }

    /// The input box and footer each agent draws under everything else.
    fn bottom(f: Face) -> String {
        match f {
            Face::Agy => format!("{RULE}\n> \n{RULE}\n  ? for shortcuts"),
            Face::Claude => format!("{RULE}\n❯ \n{RULE}\n  ? for shortcuts"),
            Face::Codex => "› Ask Codex to do anything\n  ? for shortcuts".to_string(),
            Face::Pi => format!("{RULE}\n \n{RULE}\n~/proj (main)"),
        }
    }

    /// Some words of vocab.
    fn words(vocab: &'static str, n: std::ops::Range<usize>) -> impl Strategy<Value = String> {
        vec(select(vocab.split(' ').collect::<Vec<_>>()), n).prop_map(|w| w.join(" "))
    }

    /// A line of a reply.
    fn prose() -> impl Strategy<Value = String> {
        (select(&["", "● ", "- ", "  "][..]), words(PROSE, 1..8)).prop_map(|(lead, w)| format!("{lead}{w}"))
    }

    fn lines(v: &[String]) -> String {
        v.iter().map(|l| format!("{l}\n")).collect()
    }

    /// The line an agent animates while it works, and the status it reads as.
    fn working(f: Face) -> impl Strategy<Value = (String, String)> {
        let time = prop::option::of((select(&["3s", "12s", "1m 5s", "2h 3m"][..]), select(&["·", "•"][..])));
        (words(STEP, 1..4), time, select(SPIN)).prop_map(move |(step, time, spin)| {
            let (hint, after) = match time {
                Some((t, sep)) => (format!("({t} {sep} esc to interrupt)"), format!(" ({t})")),
                None => ("(esc to interrupt)".to_string(), String::new()),
            };
            match f {
                Face::Agy => (format!("{spin} {step} {hint}"), format!("{step}{after}")),
                Face::Claude => (format!("✻ {step}… {hint}"), format!("{step}…{after}")),
                Face::Codex => (format!("• {step} {hint}"), format!("{step}{after}")),
                Face::Pi => (format!("── {spin} {step} {hint} ──────"), format!("{step}{after}")),
            }
        })
    }

    fn agent_working() -> impl Strategy<Value = (Face, (String, String))> {
        face().prop_flat_map(|f| (Just(f), working(f)))
    }

    /// A numbered list as a reply shows it; one row may carry a quote or selection mark.
    fn reply_list(marked: bool) -> impl Strategy<Value = Vec<String>> {
        let mark = if marked { Just(true).boxed() } else { any::<bool>().boxed() };
        (vec(words(PROSE, 1..5), 2..6), mark, any::<prop::sample::Index>(), select(&['>', '❯', '›'][..])).prop_map(
            |(items, mark, at, c)| {
                let at = at.index(items.len());
                let row = |(i, t): (usize, &String)| {
                    if mark && i == at { format!("{c} {}. {t}", i + 1) } else { format!("  {}. {t}", i + 1) }
                };
                items.iter().enumerate().map(row).collect()
            },
        )
    }

    proptest! {
        /// Each agent's status line just over its input box reads as work, Codex's "•" form too.
        #[test]
        fn a_status_over_the_input_box_is_work(
            (f, (line, _)) in agent_working(),
            above in vec(prose(), 0..5),
            blank in 0..3usize,
        ) {
            let screen = format!("{}{line}\n{}{}", lines(&above), "\n".repeat(blank), bottom(f));
            prop_assert!(super::working(&screen));
        }

        /// Bug: a spinner that had scrolled up into the history read as the step the agent is on.
        #[test]
        fn a_status_with_lines_under_it_is_history((f, (line, _)) in agent_working(), under in vec(prose(), 4..10)) {
            let screen = format!("{line}\n{}{}", lines(&under), bottom(f));
            prop_assert!(!super::working(&screen));
        }

        /// Bug: "50%/100" in a reply read as how full the context window is. Only the footer counts.
        #[test]
        fn a_percentage_in_a_reply_is_not_the_context(
            (f, pct, k, tenth) in (face(), 0..=100u32, 1..=2000u32, 0..10u32),
            said in (0..=100u32, 1..=999u32, select(&["k", "K", "", "M"][..]), any::<bool>()).prop_map(|(p, w, unit, codex)| {
                if codex { format!("the {w}K window · Context {p}% left now") } else { format!("coverage went from {p}%/{w}{unit} to done") }
            }),
            under in vec(prose(), 6..10),
        ) {
            let (foot, want) = match f {
                Face::Codex => (
                    format!("› Ask Codex to do anything\n  GPT-6 xhigh · {k}K window · Context {}% left · weekly 0% left\n  ? for shortcuts", 100 - pct),
                    json!({"ctxPct": pct as f64, "win": k as f64 * 1000.0}),
                ),
                Face::Pi => (
                    format!("{RULE}\n \n{RULE}\n~/proj (main)\n{pct}.{tenth}%/{k}k (auto)   gpt-6 • medium"),
                    json!({"ctxPct": format!("{pct}.{tenth}").parse::<f64>().unwrap(), "win": k as f64 * 1000.0}),
                ),
                _ => (bottom(f), Value::Null),
            };
            let screen = format!("{said}\n{}{foot}", lines(&under));
            prop_assert_eq!(usage(&screen), want);
        }

        /// Bug: a panel (/usage) kept the indent of the screen it was drawn on, or lost the
        /// indent of its own rows. The common indent goes; the rest stays.
        #[test]
        fn a_panel_loses_its_common_indent_and_keeps_the_rest(
            head in select(vec![
                format!("{RULE}\n>\n{RULE}\n"),
                "⚠ note\n▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔\n".to_string(),
                "  >_ OpenAI Codex\n\n\n\n\n".to_string(),
            ]),
            hint in select(&["  ↑/↓ Scroll · pgup/pgdown Page · esc Close", "  ←/→ to switch · Esc to close", "  ←/→ tabs · esc close"][..]),
            base in 0..6usize,
            rows in vec(prop::option::weighted(0.8, (0..6usize, words(PROSE, 1..6))), 1..20).prop_filter(
                "text first and last, never three blank rows in a row",
                |r| r[0].is_some() && r[r.len() - 1].is_some() && r.windows(3).all(|w| w.iter().any(Option::is_some)),
            ),
        ) {
            let least = rows.iter().flatten().map(|(r, _)| *r).min().unwrap_or(0);
            let body: String = rows
                .iter()
                .map(|r| r.as_ref().map_or("\n".to_string(), |(r, t)| format!("{}{t}\n", " ".repeat(base + r))))
                .collect();
            let want: Vec<String> =
                rows.iter().map(|r| r.as_ref().map_or(String::new(), |(r, t)| format!("{}{t}", " ".repeat(r - least)))).collect();
            prop_assert_eq!(&panel(&format!("{head}{body}{hint}"))["lines"], &json!(want));
        }

        /// Bug: a numbered list in a reply read as a menu waiting for an answer.
        #[test]
        fn a_numbered_list_in_a_reply_is_not_a_menu(
            f in face(),
            before in vec(prose(), 0..4),
            list in reply_list(false),
            after in vec(prose(), 0..4),
        ) {
            let screen = format!("{}{}{}{}", lines(&before), lines(&list), lines(&after), bottom(f));
            prop_assert_eq!(prompt(&screen), Value::Null);
        }

        /// Bug: the line an agent animates ("⠹ Thinking (3s · esc to interrupt)") read as a
        /// menu's key hint, so a list in the reply over it turned into a question. agy's step
        /// can name anything, words a key hint uses too.
        #[test]
        fn a_status_line_is_not_a_key_hint(
            (f, (line, _)) in agent_working(),
            agy in (select(SPIN), words(STEP, 1..3), select(HINTISH), words(STEP, 0..2))
                .prop_map(|(spin, a, h, b)| format!("{spin} {a} {h} {b} (esc to interrupt)")),
            agy_says_more in any::<bool>(),
            list in reply_list(true),
        ) {
            let line = if f == Face::Agy && agy_says_more { agy } else { line };
            let screen = format!("{}{line}\n{}", lines(&list), bottom(f));
            prop_assert_eq!(prompt(&screen), Value::Null);
        }

        /// Bugs: Claude's approval menu takes the place of its input box, and Codex marks the
        /// chosen row with "›", the mark of its input line; either way the menu was lost.
        /// A menu reads as its question, its options and the one selected.
        #[test]
        fn a_menu_reads_as_its_question_options_and_selection(
            style in 0..3u8,
            question in vec(words(PROSE, 1..6), 1..3),
            (options, sel) in vec(words(PROSE, 1..5), 2..6).prop_flat_map(|o| { let n = o.len(); (Just(o), 0..n) }),
            hint in select(&["Enter to confirm · Esc to cancel", "Tab to amend · Esc to cancel", "Esc to cancel"][..]),
            before in vec(prose(), 0..4),
        ) {
            let row = |i: usize, o: &str, mark: &str| {
                if i == sel { format!("{mark} {}. {o}", i + 1) } else { format!("{} {}. {o}", " ".repeat(mark.chars().count()), i + 1) }
            };
            let screen = match style {
                // Claude Code: under a rule, in place of its input box.
                0 => format!(
                    "{}❯ run it\n  Running curl · 9s\n{RULE}\n{}{}  {hint}",
                    lines(&before),
                    question.iter().map(|q| format!(" {q}\n")).collect::<String>(),
                    options.iter().enumerate().map(|(i, o)| format!(" {}\n", row(i, o, "❯"))).collect::<String>(),
                ),
                // agy: in a box.
                1 => format!(
                    "{}╭{RULE}╮\n{}│\n{}╰{RULE}╯\n  {hint}",
                    lines(&before),
                    question.iter().map(|q| format!("│ {q}\n")).collect::<String>(),
                    options.iter().enumerate().map(|(i, o)| format!("│ {}\n", row(i, o, "❯"))).collect::<String>(),
                ),
                // Codex: "›" on the chosen row.
                _ => format!(
                    "{}{}\n{}\n  Press enter to confirm or esc to cancel",
                    lines(&before),
                    question.iter().map(|q| format!("  {q}\n")).collect::<String>(),
                    options.iter().enumerate().map(|(i, o)| format!("  {}\n", row(i, o, "›"))).collect::<String>(),
                ),
            };
            let v = prompt(&screen);
            prop_assert_eq!(&v["options"], &json!(options), "{}", screen);
            prop_assert_eq!(&v["sel"], &json!(sel));
            if style < 2 {
                prop_assert_eq!(&v["q"], &json!(question.join("\n")));
            }
        }
    }
}
