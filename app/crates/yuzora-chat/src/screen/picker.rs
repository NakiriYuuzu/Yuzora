//! Model and effort pickers replace the editor. Only consume choices that
//! belong to a recognised picker with its keyboard hint still on screen.
use super::{depth, is_rule, marked, screen_lines, strip_number};
use serde_json::{Value, json};

pub(super) fn read(screen: &str) -> Option<Value> {
    if !screen.contains("enter") && !screen.contains("Enter") {
        return None;
    }
    let lines = screen_lines(screen);
    let (at, title, kind) = lines.iter().enumerate().rev().take(60).find_map(|(i, s)| {
        let title = s.trim();
        let kind = match title {
            "Select model" | "Switch Model" | "Select Model and Effort" => "model",
            "Set Effort" | "Effort" | "Thinking Level" | "Advanced Reasoning" => "effort",
            _ if title.starts_with("Select Reasoning Level") => "effort",
            _ if title.starts_with("Scope:") && title.contains("scoped") => "model",
            _ => return None,
        };
        Some((i, title, kind))
    })?;
    let body = &lines[at + 1..];
    let foot = body.iter().rposition(|s| s.contains("enter ") || s.contains("Enter ") || s.contains("· enter"))?;
    if body.len() - foot > 10 || body[foot + 1..].iter().any(|l| l.trim_start().starts_with(super::MARKS)) {
        return None;
    }
    let hint = body[foot.saturating_sub(1)..].join(" ").to_lowercase();
    let more_models = title == "Select model" && (hint.contains("to expand") || hint.contains("to collapse"));
    if !hint.contains("esc")
        || !(more_models || hint.contains("select") || hint.contains("default") || hint.contains("to save"))
    {
        return None;
    }
    let list = &body[..foot];
    let track = matches!(title, "Effort" | "Set Effort");
    let (options, sel) = if track {
        track_choices(list)?
    } else if title == "Thinking Level" || title.starts_with("Scope:") {
        pi_choices(list)?
    } else {
        rows(list, title == "Switch Model")?
    };
    let mut p = json!({"selector":kind, "q":title, "options":options, "sel":sel});
    if track {
        p["track"] = json!(true);
    }
    // Claude replaces its session shortcut with "enter to expand/collapse"
    // on the disclosure row. Every model still uses the session shortcut.
    if title == "Select model"
        && let Some(i) = options.iter().position(|s| disclosure(s))
    {
        p["disclosure"] = json!(i);
    }
    if more_models && p["disclosure"] != sel {
        return None;
    }
    if more_models || hint.contains("s session") || hint.contains("s to use this session only") {
        p["sessionOnly"] = json!(true);
    }
    if let Some(warning) = list.iter().find(|l| l.trim().starts_with('⚠')) {
        p["note"] = json!(warning.trim());
    }
    if title.starts_with("Scope:") && list.iter().any(|l| l.trim_start().starts_with("tab scope")) {
        p["scope"] = json!(true);
    }
    let mut above = list.iter().any(|l| scroll_marker(l) == Some('↑'));
    let mut below = list.iter().any(|l| scroll_marker(l) == Some('↓'));
    if title.starts_with("Scope:")
        && let Some((pos, total)) = list.iter().find_map(|l| counter(l))
    {
        above = pos > sel + 1;
        below = total - pos > options.len() - 1 - sel;
        p["position"] = json!(pos);
        p["total"] = json!(total);
    }
    if above || below {
        p["more"] = json!(true);
        p["above"] = json!(above);
        p["below"] = json!(below);
    }
    Some(p)
}

// Both tracks put a marker over the active label. Count columns, not bytes.
fn track_choices(lines: &[&str]) -> Option<(Vec<String>, usize)> {
    let (bar, labels) = lines.windows(2).find_map(|w| {
        let col = w[0].chars().position(|c| matches!(c, '◉' | '▲'))?;
        Some((col, w[1]))
    })?;
    // On wide screens a second control shares this row with the scale.
    let options: Vec<_> =
        labels.split_whitespace().take_while(|s| !s.eq_ignore_ascii_case("tab")).map(str::to_owned).collect();
    let mut cols = Vec::new();
    let mut start = true;
    for (col, c) in labels.chars().enumerate() {
        if start && !c.is_whitespace() {
            cols.push(col);
        }
        start = c.is_whitespace();
    }
    let sel = (0..options.len()).min_by_key(|&i| bar.abs_diff(cols[i] + options[i].chars().count() / 2))?;
    Some((options, sel))
}

fn counter(line: &str) -> Option<(usize, usize)> {
    let (pos, total) = line.trim().strip_prefix('(')?.strip_suffix(')')?.split_once('/')?;
    let (pos, total) = (pos.parse().ok()?, total.parse().ok()?);
    (pos > 0 && pos <= total).then_some((pos, total))
}

fn scroll_marker(line: &str) -> Option<char> {
    let line = line.trim();
    let arrow = line.chars().next()?;
    (matches!(arrow, '↑' | '↓') && (line.len() == arrow.len_utf8() || line.ends_with(" more"))).then_some(arrow)
}

// pi draws an arrow at the cursor and a separate check by the current model.
// A long model label can wrap at column zero, including its [provider].
fn pi_choices(lines: &[&str]) -> Option<(Vec<String>, usize)> {
    let at = lines.iter().position(|l| l.trim_start().starts_with('→'))?;
    let option =
        |s: &str| !s.trim().is_empty() && !s.trim_start().starts_with('>') && !is_rule(s) && counter(s).is_none();
    let mut first = at;
    while first > 0 && option(lines[first - 1]) {
        first -= 1;
    }
    let mut options = Vec::<String>::new();
    let mut sel = None;
    for &line in lines[first..].iter().take_while(|s| option(s)) {
        if let Some(label) = line.trim().strip_prefix('→') {
            sel = Some(options.len());
            options.push(label.trim().to_owned());
        } else if depth(line) < 2 && !line.trim_start().starts_with('✓') {
            if let Some(label) = options.last_mut() {
                label.push(' ');
                label.push_str(line.trim());
            }
        } else {
            options.push(line.trim().to_owned());
        }
    }
    Some((options, sel?))
}

fn disclosure(label: &str) -> bool {
    label.strip_prefix(['▸', '▾']).is_some_and(|text| text.trim() == "More models")
}

fn rows(lines: &[&str], agy: bool) -> Option<(Vec<String>, usize)> {
    let at = lines.iter().rposition(|l| marked(l).is_some())?;
    let (indent, _) = marked(lines[at])?;
    let mut options = Vec::<String>::new();
    let mut selected = None;
    for (i, &line) in lines.iter().enumerate() {
        let text = marked(line).map_or(line.trim(), |(_, s)| s);
        if text.is_empty() || is_rule(text) || text.starts_with("Search:") || scroll_marker(line).is_some() {
            continue;
        }
        if text.starts_with("Effort ") || text.contains("←/→") || text.starts_with("Keyboard:") {
            break;
        }
        let label = strip_number(text);
        if i == at || (agy && depth(line) == indent) || disclosure(text) || text != label {
            if i == at {
                selected = Some(options.len());
            }
            options.push(label.to_owned());
        } else if depth(line) > indent
            && let Some(option) = options.last_mut()
        {
            option.push(' ');
            option.push_str(text);
        }
    }
    Some((options, selected?))
}
