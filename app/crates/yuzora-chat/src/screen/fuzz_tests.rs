//! What a reader must not take for a dialog, and what must not change one: dialogs, hints and lists
//! quoted in a conversation, over a free input box and over a real dialog, and rows out of view. The
//! screens are the captured ones; the smallest inputs that were misread once are cases of their own.

use super::corpus_tests::{asked, expected, screens};
use super::*;
use proptest::prelude::*;
use std::sync::OnceLock;

struct Shot {
    name: String,
    agent: Agent,
    width: usize,
    lines: Vec<String>,
    waiting: Waiting,
    /// Its input box is free.
    idle: bool,
}

fn shots() -> &'static [Shot] {
    static ALL: OnceLock<Vec<Shot>> = OnceLock::new();
    ALL.get_or_init(|| {
        let spec = expected();
        let shot = |(name, text): (String, String)| {
            let (case, width) = name.rsplit_once('-').unwrap();
            let c = &spec["cases"][case];
            let agent = Agent::from_program(case.split_once('/').unwrap().0).unwrap();
            let (width, waiting, idle) = (width.parse().unwrap(), asked(&spec, c), c["idle"] == true);
            let lines = text.trim_end().lines().skip_while(|l| l.trim().is_empty()).map(str::to_owned).collect();
            Shot { agent, width, waiting, idle, lines, name }
        };
        screens().into_iter().map(shot).collect()
    })
}

/// Words and rows of a dialog that a conversation can have too.
const QUOTES: [&str; 20] = [
    "1. Red\n2. Green\n3. Blue",
    "❯ 1. Yes\n  2. No\n\nEnter to select · Esc to cancel",
    "Do you want to proceed?\n❯ 1. Yes\n  2. No",
    "Which one do you want?\n\n1. 第一個選項 😀\n2. 第二個選項\n3. 三番目 日本語",
    "Press enter to confirm or esc to go back",
    "↑/↓ to navigate · enter to select · esc to cancel",
    "Question 1/3\nWhich color?\n› 1. Red\ntab to add notes | enter to submit answer | esc to interrupt",
    "↑ 3 more lines\nesc to cancel",
    "────────────────────\nPick one\n────────────────────",
    "┏━━━━━━━━━━━━━━┓\n┃ Pick one     ┃\n┗━━━━━━━━━━━━━━┛",
    "Select login method:",
    "Choose how you want to use Codex\nSign in with ChatGPT",
    "Not logged in · run /login",
    "Context Usage\nesc to close",
    "› 1. Full Access\n\n  enter select · esc back",
    "› do this next\n  and that",
    "> 1. quoted\n> 2. quoted",
    "1. a\n2. b\n\n[Enter] ok  [Esc] cancel",
    "✔ Submit\n□ Color   □ Size   ✓ Submit  →",
    "• Working (3s • esc to interrupt)",
];

/// How each CLI draws a row of its conversation: what is before the first row, and before the others.
fn leads(agent: Agent) -> &'static [(&'static str, &'static str)] {
    match agent {
        Agent::Claude => &[("⏺ ", "  "), ("  ", "  "), ("  ⎿  ", "     "), ("❯ ", "  ")],
        Agent::Codex => &[("• ", "  "), ("  ", "  "), ("  └ ", "    "), ("› ", "  ")],
        Agent::Pi => &[(" ", " ")],
        Agent::Agy => &[("● ", "  "), ("  ", "  "), ("> ", "  ")],
    }
}

/// A quote as `agent` draws it in its conversation at `width`.
fn quoted(rows: &[&str], agent: Agent, width: usize, lead: usize) -> Vec<String> {
    let leads = leads(agent);
    let (first, next) = leads[lead % leads.len()];
    let rows = rows.iter().skip_while(|l| l.trim().is_empty()).enumerate();
    rows.map(|(i, l)| match l.trim() {
        "" => String::new(),
        _ => format!("{}{}", if i == 0 { first } else { next }, dialog::cut(l, 0, width - 6)),
    })
    .collect()
}

/// A quote: one of QUOTES, or the end of any captured screen.
fn quote() -> impl Strategy<Value = Vec<&'static str>> {
    let screen = |i: prop::sample::Index| {
        let rows = &i.get(shots()).lines;
        rows[rows.len().saturating_sub(25)..].iter().map(String::as_str).collect()
    };
    prop_oneof![
        prop::sample::select(&QUOTES[..]).prop_map(|q| q.lines().collect::<Vec<_>>()),
        any::<prop::sample::Index>().prop_map(screen),
    ]
}

/// The screens with a dialog over a conversation; what agy opens with has none.
fn asking() -> &'static [&'static Shot] {
    static ALL: OnceLock<Vec<&'static Shot>> = OnceLock::new();
    ALL.get_or_init(|| {
        let asks = |s: &&Shot| matches!(read(Some(s.agent), &s.lines.join("\n"), &s.waiting, false), Shown::Asked(_));
        // One in a pane too low for it has nothing over it.
        let over = |s: &&Shot| !s.idle && !s.name.contains("/trust") && !s.name.contains("-rows");
        shots().iter().filter(over).filter(asks).collect()
    })
}

fn squashed(s: &str) -> String {
    s.split_whitespace().collect()
}

fn at(all: &[&'static Shot], i: prop::sample::Index) -> &'static Shot {
    all[i.index(all.len())]
}

/// Codex floats these in the middle of the pane, over the conversation: quoted there whole, in a pane
/// as narrow as the box, they are the same screen.
fn same_as_floating(s: &Shot, q: &[&str]) -> bool {
    let title = q.iter().position(|l| l.trim_end().ends_with('?'));
    s.agent == Agent::Codex && s.width < 76 && title.is_some_and(|t| q[t..].iter().any(|l| l.contains("enter select · esc back")))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3_000))]

    /// Bug: Codex's own menu quoted in a reply came up as a menu, and one of its rows approved the
    /// command that waited under it.
    #[test]
    fn a_quote_over_a_free_input_box_is_nothing(
        i in any::<prop::sample::Index>(), q in quote(), lead in 0..4_usize, gap in 1..3_usize, blocked in any::<bool>(),
    ) {
        let free: Vec<&'static Shot> = shots().iter().filter(|s| s.idle && !s.name.contains("menu-") && !s.name.contains("-rows")).collect();
        let s = at(&free, i);
        if same_as_floating(s, &q) {
            return Ok(());
        }
        let lines: Vec<&str> = s.lines.iter().map(String::as_str).collect();
        let Some((top, _)) = composer(s.agent, &lines) else { return Ok(()) };
        let top = if s.agent == Agent::Codex { top } else { top - 1 };
        let mut rows = quoted(&q, s.agent, s.width, lead);
        rows.extend(vec![String::new(); gap]);
        rows.extend_from_slice(&s.lines[top..]);
        let screen = rows.join("\n");
        let shown = read(Some(s.agent), &screen, &Waiting::default(), blocked).json();
        prop_assert_eq!(shown, (Value::Null, Value::Null), "{} with\n{}", s.name, screen);
        prop_assert_eq!(typed(s.agent, &screen), typed(s.agent, &lines.join("\n")), "{} with\n{}", s.name, screen);
    }

    #[test]
    fn a_quote_over_a_dialog_leaves_the_dialog_as_it_is(
        i in any::<prop::sample::Index>(), q in quote(), lead in 0..4_usize, gap in 1..3_usize,
    ) {
        let s = at(asking(), i);
        if same_as_floating(s, &q) {
            return Ok(());
        }
        let mut rows = quoted(&q, s.agent, s.width, lead);
        // Codex's dialogs are two empty rows under the conversation.
        rows.extend(vec![String::new(); if s.agent == Agent::Codex { 2 } else { gap }]);
        let was = read(Some(s.agent), &s.lines.join("\n"), &s.waiting, false).json();
        let lines: Vec<&str> = s.lines.iter().map(String::as_str).collect();
        // One that floats is in the middle of the pane: what is over it takes the place of what was.
        let floats = s.agent == Agent::Codex && composer(s.agent, &lines).is_some();
        // The conversation shows beside the box.
        let word = was.0["q"].as_str().and_then(|q| q.split_whitespace().next()).unwrap_or("");
        let title = |l: &&str| l.find(word).is_some_and(|at| l.trim_end().ends_with('?') || at > 2 && l.contains('?'));
        let over = if floats { lines.iter().rposition(title).unwrap() } else { 0 };
        while floats && rows.len() < over {
            rows.insert(0, String::new());
        }
        let mut rows = rows.split_off(if floats { rows.len() - over } else { 0 });
        rows.extend_from_slice(&s.lines[over..]);
        let screen = rows.join("\n");
        prop_assert_eq!(read(Some(s.agent), &screen, &s.waiting, false).json(), was, "{} under\n{}", s.name, screen);
    }

    /// Rows that leave at the top take answers with them, and never make one.
    #[test]
    fn a_row_out_of_view_never_becomes_an_answer(i in any::<prop::sample::Index>(), gone in 1..40_usize) {
        let s = at(asking(), i);
        let answers = |rows: &[String]| -> Vec<String> {
            let letters = |o: &dialog::Opt| squashed(&format!("{}{}", o.label, o.desc));
            match read(Some(s.agent), &rows.join("\n"), &Waiting::default(), false) {
                Shown::Asked(d) => d.options.iter().map(letters).collect(),
                _ => Vec::new(),
            }
        };
        let all = answers(&s.lines);
        // Down to the list: without its first rows no CLI leaves out that there are more.
        let first = all.first().map_or("", |o| o.split_at(o.char_indices().nth(4).map_or(o.len(), |(i, _)| i)).0);
        let list = s.lines.iter().rposition(|l| squashed(l).contains(first)).unwrap_or(0);
        for o in answers(&s.lines[gone.min(list)..]) {
            let known = all.iter().any(|a| a.starts_with(&o) || o.starts_with(a.as_str()));
            prop_assert!(known, "{} without {} rows: {}", s.name, gone, o);
        }
    }
}

/// Rows of a command that look like the CLI's own marks: a cut, a tool, a spinner, its banner, its end.
const ROWS: [&str; 14] = [
    "▸ Faster start",
    "Worked for 2s",
    ">_ OpenAI Codex",
    "↓ 3 more",
    "[… 3 lines]",
    "… (f for full diff)",
    "Submit with unanswered questions?",
    "Run this command?",
    "1. Yes",
    "────────────────",
    "╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌",
    "Reason: none",
    "• Ran ls",
    "",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_000))]

    /// Bug: a command with the row "▸ …" or "Worked for …" lost it, and what was over it, on a card that
    /// looked whole: what runs wasn't what was approved.
    #[test]
    fn every_row_of_a_command_shows_or_the_card_says_that_it_is_cut(
        rows in prop::collection::vec(prop::sample::select(&ROWS[..]), 1..5), at in 0..3_usize,
    ) {
        let command: Vec<&str> = std::iter::once("rm -rf ./old").chain(rows).chain(["cp -R ./new ."]).collect();
        let drawn = |lead: &str| command.iter().map(|l| format!("{lead}{l}").trim_end().to_owned()).collect::<Vec<_>>().join("\n");
        let rule = "─".repeat(60);
        let (agent, screen) = [
            (Agent::Claude, format!(
                "⏺ I do it.\n\n{rule}\n Bash command\n Update\n\n{dash}\n{}\n{dash}\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n tab to amend · esc to cancel",
                drawn(" │ "), dash = "╌".repeat(60),
            )),
            (Agent::Codex, format!(
                "› do it\n\n\n\n  Would you like to run the following command?\n\n  Environment: local\n\n  $ {}\n\n\n› 1. Yes, proceed (y)\n  2. No, and tell Codex what to do differently (esc)\n\n  Press enter to confirm or esc to cancel",
                drawn("  ").trim_start(),
            )),
            (Agent::Agy, format!(
                "● I do it.\n\nCommand\n{rule}\n\nRequesting permission for:\n{}\n\nRun this command?\n> 1. Yes, run command\n  2. No, cancel\n\n  ↑/↓ Navigate · tab Amend · ctrl+g edit/expand command\nesc to cancel            Gemini Helium · low · ⚑ 1 needs you",
                drawn("   "),
            )),
        ][at].clone();
        let (prompt, panel) = read(Some(agent), &screen, &Waiting::default(), true).json();
        let shown = squashed(prompt["detail"].as_str().unwrap_or(""));
        let whole = shown == squashed(&command.join("\n"));
        prop_assert!(whole || !prompt["cut"].is_null() || panel["asks"] == true, "{}\n{} {}", screen, prompt, panel);
    }
}

/// The smallest screens that read as something they aren't.
#[test]
fn what_was_misread_once() {
    const R: &str = "────────────────────────────────────────";
    let show = |agent, s: &str| super::live(Some(agent), s, &Waiting::default(), false);
    let labels = |v: &Value| -> Vec<String> {
        v["options"].as_array().into_iter().flatten().map(|o| o["label"].as_str().unwrap().to_owned()).collect()
    };
    let nothing = (Value::Null, Value::Null);
    let answers = ["Yes, proceed", "No"];
    let approval = "  Would you like to run the following command?\n\n  $ rm x\n\n› 1. Yes, proceed (y)\n  2. No (esc)\n\n  Press enter to confirm or esc to cancel";

    let menu = "• Codex draws its menu like this:\n\n  › 1. Full Access\n\n    enter select · esc back\n\n";
    assert_eq!(show(Agent::Codex, &format!("{menu}› Ask Codex to do anything\n\n  gpt-6")), nothing);
    assert_eq!(
        labels(&show(Agent::Codex, &format!("{menu}\n{approval}")).0),
        answers,
        "a quoted menu over an approval"
    );

    let code = "\n  Would you like to run the following command?\n\n  $ python3 - <<EOF\n\n      x = 1\n  [… 68 lines] ⌃a view all\n› 1. Yes, proceed (y)\n  2. No (esc)\n  Press enter to confirm or esc to cancel";
    let (p, _) = show(Agent::Codex, code);
    assert_eq!(labels(&p), answers, "code is no answer");
    assert!(p["detail"].as_str().unwrap().contains("python3") && !p["cut"].is_null(), "{p}");

    let gap = "\n  Would you like to run the following command?\n\n  $ python3 - <<EOF\n  import os\n\n\n  def f():\n\n› 1. Yes, proceed (y)\n  2. No (esc)\n\n  Press enter to confirm or esc to cancel";
    let (p, _) = show(Agent::Codex, gap);
    assert_eq!(
        (labels(&p), &p["q"]),
        (answers.map(str::to_owned).to_vec(), &json!("Would you like to run the following command?"))
    );
    assert!(p["detail"].as_str().unwrap().starts_with("python3 - <<EOF"), "{p}");

    let asked = "› hello\n\n\n  Question 1/1 (1 unanswered)\n  Which color?\n\n  › 1. Red\n    2. Green\n\n  tab to add notes | enter to submit answer";
    let (p, _) = show(Agent::Codex, asked);
    assert_eq!(
        (&p["q"], labels(&p)[..2].to_vec()),
        (&json!("Which color?"), vec!["Red".to_owned(), "Green".to_owned()])
    );

    for n in ["1 more line", "2 more lines"] {
        let s = format!(
            " Ask · Color\n\n  Which color?\n\n  ❯ 1. Red\n    2. Type something else\n ↑ {n}\n enter to select · esc to cancel"
        );
        let (p, _) = show(Agent::Claude, &s);
        assert_eq!(
            (labels(&p), &p["kind"]),
            (vec!["Red".to_owned(), "Type something else".to_owned()], &json!("question")),
            "{n}"
        );
    }
    let low = format!(
        "{R}\n  │ for the importer?\n\n  ❯ 1. Stream\n    ↓ 3 more\n ↑ 9 more lines\n enter to select · esc to cancel"
    );
    let (p, _) = show(Agent::Claude, &low);
    assert_eq!((labels(&p), &p["more"]["below"]), (vec!["Stream".to_owned()], &json!(3)), "{p}");
    assert!(!p["cut"].is_null());

    // pi's lower rule is off the screen; a draft that reads like a hint is a draft.
    let (p, n) = show(
        Agent::Pi,
        &format!(
            "{R}\n Which color?\n → 1. Red\n   2. Green\n\n ↑↓ navigate  enter select  escape/ctrl+c cancel\n~/x\n1.2%/100k (auto)"
        ),
    );
    assert!(p["q"] == "Which color?" || !n.is_null(), "{p} {n}");
    let draft = format!("{R}\n1. yes\n\nenter to select, esc to cancel\n{R}\n~/x\n1.2%/100k (auto)");
    assert_eq!(show(Agent::Pi, &draft), nothing);

    // Its first word didn't fit behind the number.
    let agy = format!(
        "Question\n{R}\n\nQuestion 1/1:\n目前匯入器會先把每一筆紀錄都讀進記憶體\n\n> 1. A\n  2. Write-in...\n\n  ↑/↓ Navigate · enter Select · esc Skip\nesc to cancel"
    );
    assert_eq!(show(Agent::Agy, &agy).0["q"], "目前匯入器會先把每一筆紀錄都讀進記憶體");
}
