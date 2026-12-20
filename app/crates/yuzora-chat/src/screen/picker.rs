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
    if !hint.contains("esc") || !(hint.contains("select") || hint.contains("default") || hint.contains("to save")) {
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
    if hint.contains("s session") || hint.contains("s to use this session only") {
        p["sessionOnly"] = json!(true);
    }
    if let Some(warning) = list.iter().find(|l| l.trim().starts_with('⚠')) {
        p["note"] = json!(warning.trim());
    }
    if list.iter().any(|l| matches!(l.trim(), "↑" | "↓") || l.trim().ends_with(" more")) {
        p["more"] = json!(true);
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

// pi draws an arrow at the cursor and a separate check by the current model.
fn pi_choices(lines: &[&str]) -> Option<(Vec<String>, usize)> {
    let at = lines.iter().position(|l| l.trim_start().starts_with('→'))?;
    let option = |s: &str| {
        let s = s.trim_start();
        s.starts_with('→') || s.starts_with('✓') || (!s.is_empty() && !is_rule(s))
    };
    let mut first = at;
    while first > 0 && option(lines[first - 1]) && lines[first - 1].trim() != ">" {
        first -= 1;
    }
    let options = lines[first..]
        .iter()
        .take_while(|s| option(s))
        .map(|s| s.trim().trim_start_matches('→').trim().to_string())
        .collect();
    Some((options, at - first))
}

fn rows(lines: &[&str], agy: bool) -> Option<(Vec<String>, usize)> {
    let at = lines.iter().rposition(|l| marked(l).is_some())?;
    let (indent, _) = marked(lines[at])?;
    let mut options = Vec::<String>::new();
    let mut selected = None;
    for (i, &line) in lines.iter().enumerate() {
        let text = marked(line).map_or(line.trim(), |(_, s)| s);
        if text.is_empty() || is_rule(text) || text.starts_with("Search:") {
            continue;
        }
        if text.starts_with("Effort ") || text.contains("←/→") || text.starts_with("Keyboard:") {
            break;
        }
        let label = strip_number(text);
        if i == at || (agy && depth(line) == indent) || text.starts_with('▸') || text != label {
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
