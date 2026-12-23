//! The parts of a screen that are not a dialog, and the pickers' marks and keys.

use super::*;
use crate::input::{Act, Step, plan};

fn live(agent: Agent, screen: &str) -> (Value, Value) {
    super::live(Some(agent), screen, &Waiting::default(), false)
}

/// The keys that choose row i.
fn keys(agent: Agent, screen: &str, i: usize) -> Option<Vec<String>> {
    let Shown::Asked(d) = read(Some(agent), screen, &Waiting::default(), false) else { return None };
    let steps = plan(agent, &d, &Act::Pick(i)).ok()?;
    let keys = steps.into_iter().map(|step| match step {
        Step::Keys(keys) => Some(keys),
        Step::Session(_) => Some(vec!["s".to_owned()]),
        Step::On(_) => Some(Vec::new()),
        _ => None,
    });
    Some(keys.collect::<Option<Vec<_>>>()?.concat())
}

fn footer(agent: Agent, screen: &str) -> Value {
    super::footer(Some(agent), screen)
}

fn labels(p: &Value) -> Vec<&str> {
    p["options"].as_array().into_iter().flatten().filter_map(|o| o["label"].as_str()).collect()
}

#[test]
fn direct_context_indicators_do_not_require_a_command_or_consume_quota_percentages() {
    let agy = "──────────────\n>\n────────────── ctx 5% ──\n? for shortcuts    plan · Gemini Helium · low";
    assert_eq!(footer(Agent::Agy, agy)["statusLeft"], 95.0);
    let next = footer(Agent::Agy, &agy.replace("5%", "100%"));
    assert_eq!(keep_context(next, &footer(Agent::Agy, agy))["statusLeft"], 0.0);
    let claude = "──────────────\n❯ \n──────────────\n ✦ Opus 5.5 · ◕ ━━━╍╍ 51% · ↯ 9 t/s · 7d ━━━━╍ 83%|5d";
    assert_eq!(footer(Agent::Claude, claude)["statusLeft"], 51.0);
    assert_eq!(footer(Agent::Claude, &claude.replace("51%", "51%|428k"))["win"], 428000.0);
    for (text, left) in [("Context 76% left", 76.0), ("ctx 3% used", 97.0), ("0% context remaining", 0.0)] {
        assert_eq!(
            footer(Agent::Claude, &format!("──────────────\n❯\n──────────────\n {text} · 7d 80%"))["statusLeft"],
            left
        );
    }
    for s in [
        "──────────────\n❯ ctx 9% used\n──────────────\n ✦ Opus · 7d ━━━ 80% · 5h 40%",
        "ctx 40% used\n──────────────\n>\n──────────────\n plan · Test · low",
        "──────────────\n>\n────────────── ctx 105% ──",
        "──────────────\n>\n──────────────\n ✦ Opus · ◕ ━━━ · 7d 60%",
        "──────────────\n>\n──────────────\n Up to 30% off · 7d 90% left",
    ] {
        for agent in [Agent::Agy, Agent::Claude] {
            assert!(footer(agent, s)["statusLeft"].is_null(), "{s}");
        }
    }
}

#[test]
fn only_images_in_the_live_editor_count() {
    assert_eq!(images("› [Image #1] Hello\n• Answer\n› Ask Codex to do anything\n  80% left"), 0);
    assert_eq!(images("› [Image #1][Image #2]\n  80% left"), 2);
    assert_eq!(images("────────────\n❯ [Image #1]\n────────────"), 1);
    assert_eq!(images("  ▸ 📎 1 media attached (file, 74 B, image/png)\n────────────\n>\n────────────"), 1);
}

#[test]
fn context_queries_only_expose_the_remaining_share() {
    let agy = "──────────────\n>\n──────────────\n└ Context Usage\n27.0k/840.0k tokens (3.2%)\nToken usage by category\n◉ Skills: 8.9k tokens (1.1%)\n□ Free space: 813.0k (96.8%)\n ctrl+home Top · esc Close\n plan · Test · medium";
    let panel = live(Agent::Agy, agy).1;
    assert_eq!(panel["remaining"], 96.8);
    assert!(!panel.to_string().contains("Skills"));
    assert_eq!(footer(Agent::Agy, agy)["win"], 840000.0);
    let report = footer(Agent::Agy, agy);
    let closed = keep_context(json!({"model":"Test","effort":"medium"}), &report);
    assert_eq!(closed["remaining"], 96.8);
    assert!(keep_context(json!({"model":"Other"}), &closed)["remaining"].is_null());
    let claude = "❯ /context\n  ⎿  Context usage\n     ⛀ ⛀   91.3k/428k tokens (21%)\n     ⛶ Free space: 303.7k (71%)\n     ⛝ Autocompact buffer: 33k (8%)\n──────────────\n❯\n──────────────\n  ✦ Sonnet · 7d 84%";
    assert_eq!(footer(Agent::Claude, claude)["remaining"], 71.0);
    assert_eq!(footer(Agent::Claude, claude)["win"], 428000.0);
    assert!(footer(Agent::Claude, &claude.replace("❯ /context", "❯ explain this"))["remaining"].is_null());
}

#[test]
fn a_sign_in_dialog_is_never_an_approval_or_a_composer() {
    let login = "Choose how you want to use Codex.\n> 1. Sign in with ChatGPT\n  2. Sign in with Device Code\n Press enter to continue";
    let (p, panel) = live(Agent::Codex, login);
    assert!(p.is_null());
    assert_eq!(panel, json!({"auth":true}));
    let logged_out = "───────────────\n❯\n───────────────\n  ⏵⏵ auto mode on\n    Not logged in · run /login";
    assert_eq!(live(Agent::Claude, logged_out).1, json!({"auth":true}));
    // A row of the conversation: there is no input box, so the screen shows as it is.
    let quoted = "❯ Explain Not logged in · run /login";
    assert_eq!(live(Agent::Claude, quoted), (Value::Null, json!({"lines": [quoted], "hint": "", "raw": true})));
}

// A hidden terminal can retain the grid width it had before a split.
// Claude uses the extra columns for the separate Ultracode shortcut.
#[test]
fn a_shortcut_beside_an_effort_track_is_not_a_level() {
    let claude = "  Effort\n      Faster                         Smarter\n      ──────────▲───────────────────────────────\n      low     medium     high     xhigh      max\n\n  ←/→ to adjust · s to use this session only · enter\n  to save · esc to cancel";
    let wide = claude.replace("─────\n", "─────      Ultracode  off\n").replace("max\n", "max      tab to toggle\n");
    for s in [claude, &wide] {
        let p = live(Agent::Claude, s).0;
        assert_eq!(p["selector"], "effort");
        assert_eq!(labels(&p), ["low", "medium", "high", "xhigh", "max"]);
        assert_eq!(p["sel"], 1);
        assert_eq!(keys(Agent::Claude, s, 3).unwrap(), ["right", "right", "s"]);
    }
    assert_eq!(keys(Agent::Claude, &claude.replace('▲', "─"), 3), None);
}

#[test]
fn pi_arrow_and_current_check_are_independent() {
    for (heading, kind) in [("Thinking Level", "effort"), ("Scope: all | scoped", "model")] {
        let s = format!(
            "─────────────\n{heading}\n\n>\n\n  ✓ one     First\n→   two     Second\n    three   Third\n\n  Enter to select · Ctrl+S to set as default ·\nEscape/Ctrl+C to cancel\n──────────────\n0.4%/428k (auto)  model • medium"
        );
        let p = live(Agent::Pi, &s).0;
        assert_eq!(p["selector"], kind, "{s}");
        assert_eq!(p["sel"], 1);
        assert_eq!(p["options"][0]["checked"], true);
        assert_eq!(p["options"].as_array().unwrap().len(), 3);
        assert_eq!(keys(Agent::Pi, &s, 0).unwrap(), ["up", "enter"]);
    }
}

#[test]
fn claude_expand_and_collapse_stay_in_the_model_picker_and_never_save_a_default() {
    let menu = |list: &str, hint: &str| {
        format!(
            "  Select model\n  Your pick is the default for new sessions.\n\n{list}\n\n  ↑/↓ to navigate · {hint} · esc to cancel"
        )
    };
    let save = "s to use this session only · enter to save";
    let collapsed = menu("  ❯ 1.  Alpha ✔\n    ▸   More models", save);
    let expand = menu("    1.  Alpha ✔\n  ❯ ▸   More models", "enter to expand");
    let collapse = menu("    1.  Alpha ✔\n  ❯ ▾   More models\n    2.  Beta", "enter to collapse");
    let expanded = menu("    1.  Alpha ✔\n    ▾   More models\n  ❯ 2.  Beta", save);
    for (s, selected, more) in [
        (&collapsed, 0, vec!["down", "enter"]),
        (&expand, 1, vec!["enter"]),
        (&collapse, 1, vec!["enter"]),
        (&expanded, 2, vec!["up", "enter"]),
    ] {
        let p = live(Agent::Claude, s).0;
        assert_eq!(p["selector"], "model", "{s}");
        assert_eq!(p["sel"], selected);
        assert_eq!(p["disclosure"], 1);
        assert_eq!(keys(Agent::Claude, s, 1).unwrap(), more);
        assert_eq!(keys(Agent::Claude, s, 0).unwrap()[selected as usize], "s");
    }
    assert_eq!(live(Agent::Claude, &expanded).0["options"].as_array().unwrap().len(), 3);
}

#[test]
fn wrapped_context_ignores_the_weekly_quota() {
    let s = "› Ask Codex to do anything\n  GPT-6.3-Astra max fast · 428K window · Context 98%\n  left · weekly 92% left\n  ← for agents";
    assert_eq!(usage(s), json!({"ctxPct":2.0,"win":428000.0}));
    assert_eq!(footer(Agent::Codex, s)["model"], "GPT-6.3-Astra");
    assert_eq!(footer(Agent::Codex, s)["effort"], "max");
    let rules = "─────────────\n\n─────────────";
    assert_eq!(footer(Agent::Pi, &format!("{rules}\n 0.4%/428k (auto)  model • medi"))["effort"], "medium");
    assert_eq!(
        footer(Agent::Agy, &format!("{rules}\n ? for shortcuts      plan · Claude Sonnet 5.5 · medium"))["model"],
        "Claude Sonnet 5.5"
    );
    let boxed = rules.replace("\n\n", "\n❯\n");
    assert_eq!(footer(Agent::Claude, &format!("{boxed}\n ✦ Haiku 5.5 · 7d ━━ 84%"))["model"], "Haiku 5.5");
    assert_eq!(footer(Agent::Pi, &format!("{rules}\n 0.4%/428k (auto)  model • thinking off"))["effort"], "off");
    let claude = footer(
        Agent::Claude,
        &format!("{boxed}\n ✦ Haiku 5.5 · 7d ━━ 84%\n  ? for shortcuts            ◐ medium · /effort"),
    );
    assert_eq!((&claude["model"], &claude["effort"]), (&json!("Haiku 5.5"), &json!("medium")));
}

/// Bug: the keys of /scroll-speed were the model's name on the button: "enter to save". Only a CLI's own
/// status line names one, and only while its input box is there.
#[test]
fn the_rows_of_a_panel_or_a_reply_name_no_model() {
    let speed = format!(
        "⏺ ok\n{}\n  Scroll speed\n\n  Speed: 1 line per notch (auto)\n\n  ←/→ to adjust · r to reset to auto · enter to save · low",
        "▔".repeat(60)
    );
    let quoted =
        "  ? for shortcuts      plan · Claude Sonnet 5.5 · medium\n  ✦ Haiku 5.5 · high\n  GPT-6.1 Terra ultra";
    for agent in [Agent::Claude, Agent::Codex, Agent::Pi, Agent::Agy] {
        assert!(footer(agent, &speed)["model"].is_null(), "{agent:?}");
        let boxed = if agent == Agent::Codex { "› hi\n".to_owned() } else { format!("{RULE}\n>\n{RULE}\n~/proj") };
        assert!(footer(agent, &format!("{quoted}\n\n{boxed}"))["model"].is_null(), "{agent:?}");
    }
    assert_eq!(super::footer(None, &speed), Value::Null);
}

/// Bug: Claude's /context table in a reply of agy was agy's own context panel, over a free input box.
#[test]
fn a_context_table_in_a_reply_is_no_panel() {
    let table = "❯ /context\n  ⎿  Context Usage\n     50k/200k tokens (25%)\n     Free space: 150k (75%)";
    for table in [table.to_owned(), table.replace("❯ /context\n  ⎿  ", "└ ")] {
        let idle = format!("{table}\n\n{RULE}\n>\n{RULE}\n? for shortcuts    plan · Gemini Helium · low");
        assert_eq!(live(Agent::Agy, &idle), (Value::Null, Value::Null), "{table}");
        assert!(footer(Agent::Agy, &idle)["remaining"].is_null(), "{table}");
    }
}

/// Bug: "Question 2: …" with a numbered list under it, in the person's own message, was Codex's heading
/// of a question: the message couldn't be sent, and blocked what followed.
#[test]
fn a_message_that_answers_a_question_is_a_draft() {
    let s = "• Done\n\n› Question 2: take these\n    1. the first\n    2. the second\n\n  GPT-6-Luna low · /tmp";
    assert_eq!(live(Agent::Codex, s), (Value::Null, Value::Null));
    assert_eq!(super::typed(Agent::Codex, s).as_deref(), Some("Question 2: take these\n1. the first\n2. the second"));
}

#[test]
fn codex_s_input_box_at_ultra_and_a_model_with_a_space_in_its_name() {
    let s = "• Done\n\n  Local  ⌃x b cycle\n» Ask Codex to do anything\n  GPT-6.1 Terra ultra fast · 451K window · Context 100% left\n  ← for agents · ? for shortcuts";
    assert_eq!(live(Agent::Codex, s), (Value::Null, Value::Null));
    assert_eq!(
        (&footer(Agent::Codex, s)["model"], &footer(Agent::Codex, s)["effort"]),
        (&json!("GPT-6.1 Terra"), &json!("ultra"))
    );
    let typed = |s: &str| super::typed(Agent::Codex, s);
    let foot = "\n\n  GPT-6.1 Terra ultra · 451K window · Context 100% left";
    assert_eq!(typed(&format!("text\n\n» /model\n  now{foot}")).as_deref(), Some("/model\nnow"));
    assert_eq!(typed(s).as_deref(), Some(""));
    // One with empty rows in it, longer than a box usually is, that reads like a dialog.
    let long = format!(
        "• Done\n\n› 1. first\n\n  2. second\n\n  3. a\n  4. b\n  5. c\n  6. d\n  7. e\n\n  enter it, esc to close{foot}"
    );
    assert!(typed(&long).unwrap().starts_with("1. first\n\n2. second") && typed(&long).unwrap().ends_with("close"));
    assert_eq!(live(Agent::Codex, &long), (Value::Null, Value::Null));
}

#[test]
fn what_is_typed_with_the_commands_listed_beside_it() {
    let rule = "─────────────────────────";
    let agy = format!(
        "{rule}\n> /\n{rule}\n> /add-dir   Add a directory\n  /agents    Agents\n   ↓ 48 more\n  ↑/↓ Navigate · enter Select · tab Complete\nesc to cancel      auto · Gemini Helium · low"
    );
    assert_eq!(super::typed(Agent::Agy, &agy).as_deref(), Some("/"));
    let claude = format!("  ❯ /pr    Use when writing\n    /claude-api\n{rule}\n❯ hi/\n{rule}\n  ? for shortcuts");
    assert_eq!(super::typed(Agent::Claude, &claude).as_deref(), Some("hi/"));
    let draft = format!("{rule}\n❯ one\n\n  /\n{rule}\n  ? for shortcuts");
    assert_eq!(super::typed(Agent::Claude, &draft).as_deref(), Some("one\n\n/"));
    let pi = format!(
        "{rule}\n/\n{rule}\n→ settings   Open settings menu\n  model      Select model\n  (1/108)\n/tmp\n0.0%/400k (auto)   m • medium"
    );
    assert_eq!(super::typed(Agent::Pi, &pi).as_deref(), Some("/"));
    let busy = format!("{rule}\nan older rule\n\n── ⠋ Working ────────\nwait\n\n/\n{rule}\n/tmp");
    assert_eq!(super::typed(Agent::Pi, &busy).as_deref(), Some("wait\n\n/"));
    let codex = "› /model   choose\n  /keymap  remap\n\n› /\n\n  GPT-6 low · 451K window · Context 9% left";
    assert_eq!(super::typed(Agent::Codex, codex).as_deref(), Some("/"));
}

#[test]
fn a_command_of_several_lines_is_shown_without_its_gutter() {
    let rule = "─".repeat(60);
    let s = format!(
        "{rule}\n Bash command\n\n   │ cd /tmp\n   │\n   │   ls -la\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n tab to amend · esc to cancel"
    );
    assert_eq!(live(Agent::Claude, &s).0["detail"], "cd /tmp\n\n  ls -la");
}

/// Bug: one row under agy's box or a hint quoted in a reply of pi's was drawn as a panel, over nothing.
#[test]
fn a_remark_under_the_box_and_a_hint_in_a_reply_are_no_panels() {
    let rule = "─".repeat(60);
    let agy =
        |said: &str| format!("● Done\n{rule}\n>\n{rule}\n  {said}\n\n? for shortcuts      auto · Gemini Helium · low");
    assert_eq!(live(Agent::Agy, &agy("press esc again to rewind")), (Value::Null, Value::Null));
    assert_ne!(live(Agent::Agy, &agy("Settings")).1, Value::Null);
    let pi = format!(
        " It ends in this row:\n\n ↑↓ navigate • enter select • esc cancel\n\n Press Enter then.\n\n{rule}\n\n{rule}\n/tmp\n0.0%/400k (auto)   m • medium"
    );
    assert_eq!(live(Agent::Pi, &pi), (Value::Null, Value::Null));
}

#[test]
fn agy_s_model_of_two_has_no_effort_of_its_own() {
    let s = "─────────────────────────\n>\n─────────────────────────\nSwitch Model\n\n  Search:\n          ────────────────────\n\n  Gemini Neon\n> Orchestrator\n\n▸ Planner   ◂ [Gemini Neon] ▸        1 of 3    Effort    ●━━━━━━━●━━━━━━━◉───────○    high\n  Executor     Gemini Helium         1 of 4    Effort    ●━━━━━━━●━━━━━━━◉───────○    high\n\nKeyboard: ↑/↓ Navigate  ←/→ Planner  tab Next Field  enter Select  esc Go Back";
    let d = live(Agent::Agy, s).0;
    assert_eq!((&d["selector"], &d["sel"]), (&json!("model"), &json!(1)), "{d}");
    assert!(d["effort"].is_null() && d["efforts"].is_null(), "{d}");
}

const RULE: &str = "────────────────────────────────────────";

/// Bug: agy is "blocked" on every plan it has finished, with its input box free for the reply: old
/// conversation came up as a panel, and nothing could be sent.
#[test]
fn a_blocked_agent_with_a_free_input_box_shows_nothing() {
    let read = |agent, s: &str| super::live(Some(agent), s, &Waiting::default(), true);
    let plan = format!(
        "  Please review it and reply to approve.\n{RULE}\n>\n{RULE}\n? for shortcuts    plan · Gemini Hydrogen · low"
    );
    assert_eq!(read(Agent::Agy, &plan), (Value::Null, Value::Null));
    // A question it holds back and doesn't show: its status line says so.
    let held = plan.replace("? for shortcuts", "● 1 agent needs you");
    let panel = read(Agent::Agy, &held).1;
    assert_eq!((&panel["lines"][0], &panel["raw"]), (&json!("  Please review it and reply to approve."), &json!(true)));
    assert_eq!(panel["asks"], true, "an empty Enter must not answer it");
    for (agent, foot) in [
        (Agent::Claude, format!("{RULE}\n❯\n{RULE}\n  ? for shortcuts")),
        (Agent::Codex, "› Ask Codex to do anything\n\n  gpt-6 low".to_owned()),
        (Agent::Pi, format!("{RULE}\n\n{RULE}\n~/proj")),
    ] {
        assert_eq!(read(agent, &format!("Done.\n\n{foot}")), (Value::Null, Value::Null), "{agent:?}");
    }
    assert!(!read(Agent::Claude, "● Done\n  odd").1.is_null(), "no box: something is over it");
}

/// Bug: the words of a sign-in page in a reply hid a real approval.
#[test]
fn a_reply_that_names_a_sign_in_page_is_not_one() {
    for words in [
        "Select login method:",
        "Choose how you want to use Codex\n  Sign in with ChatGPT",
        "Not logged in · run /login",
    ] {
        let ask = format!(
            "⏺ It prints:\n\n  {words}\n\n{RULE}\n Bash command\n\n   ls\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n Esc to cancel · Tab to amend"
        );
        let (p, n) = live(Agent::Claude, &ask);
        assert_eq!((labels(&p), n), (vec!["Yes", "No"], Value::Null), "{words}");
        let idle = format!("⏺ It prints:\n\n  {words}\n\n{RULE}\n❯\n{RULE}\n  ? for shortcuts");
        assert_eq!(live(Agent::Claude, &idle), (Value::Null, Value::Null), "{words}");
    }
}

/// Bug: a question with the answer "Sign in with Google" was a sign-in page, and so was a list with a
/// session of that name: the chat hid it.
#[test]
fn an_answer_or_a_row_that_names_a_sign_in_is_not_one() {
    let google = format!(
        "{RULE}\n  Ask · Login\n\n  Which sign-in should the site have?\n  ❯ 1. Sign in with Google\n    2. Select login method\n    3. Type something else\n\n  enter to select · esc to cancel"
    );
    assert_eq!(labels(&live(Agent::Claude, &google).0)[0], "Sign in with Google");
    let list = "▔▔▔▔▔▔▔▔▔▔▔▔\n  Resume session\n\n  ❯ Sign in with Google\n    Select login method\n\n  enter to resume · esc to close";
    assert_eq!(live(Agent::Claude, list).1["lines"][0], "Resume session");
    let codex = "› hello\n\n• I ask.\n\n\n  Question 1/1 (1 unanswered)\n  Which one?\n  › 1. Sign in with ChatGPT  Ours\n    2. Choose how you want to use Codex\n  option 1/2 | enter to submit answer\n  esc to interrupt";
    assert_eq!(labels(&live(Agent::Codex, codex).0)[0], "Sign in with ChatGPT");
    // With a question open no page is a sign-in.
    let page = "▔▔▔▔▔▔▔▔▔▔▔▔\n  Login\n\n  Select login method:\n\n  ❯ 1. Claude account\n\n  esc to cancel";
    assert_eq!(live(Agent::Claude, page).1, json!({"auth": true, "closes": true}));
    let ask = crate::ask::Ask::of(Some("c"), &json!({"questions": [{"question": "Which one?", "options": []}]}));
    let waiting = Waiting { asks: ask.into_iter().collect(), ..Waiting::default() };
    assert_eq!(super::live(Some(Agent::Claude), page, &waiting, false).1["lines"][0], "Login");
}

/// Bug: a draft longer than the box shows read as a panel, and the chat wouldn't send.
#[test]
fn a_draft_that_scrolls_is_still_a_draft() {
    let claude =
        "⏺ Done\n\n─── ↑ 1 more ───────────────────\n  b\n  c\n────────────────────────────────\n  ? for shortcuts";
    assert_eq!(super::typed(Agent::Claude, claude).as_deref(), Some("b\nc"));
    assert_eq!(super::live(Some(Agent::Claude), claude, &Waiting::default(), true), (Value::Null, Value::Null));
    let low = "Claude Code\n\n─── ↑ 1 more ───────────────────\n  2. no\n\n  enter to select, esc to cancel";
    assert_eq!(super::typed(Agent::Claude, low).as_deref(), Some("2. no\n\nenter to select, esc to cancel"));
    assert_eq!(live(Agent::Claude, low), (Value::Null, Value::Null));
    let long: String = (2..16).map(|i| format!("  row {i}\n")).collect();
    let codex = format!("• Done\n\n› row 1\n{long}");
    assert!(super::typed(Agent::Codex, &codex).is_some_and(|t| t.starts_with("row 1\nrow 2") && t.ends_with("row 15")));
    assert_eq!(live(Agent::Codex, &codex), (Value::Null, Value::Null));
    // The message over a question is no draft.
    let asked = "› hello\n\n\n  Question 1/1 (1 unanswered)\n  Which color?\n\n  › 1. Red\n    2. Green";
    assert_eq!(super::typed(Agent::Codex, asked), None);
}

/// Bug: the dots Codex animates while it starts with a new model hid its box, and a message was refused.
#[test]
fn dots_over_codex_s_input_box_are_empty_cells() {
    let s = "• Done\n⠂⠄    ⡀  ⠈\n› Ask Codex to do anything ⠐\n ⠁    ⠠⠂\n  GPT-6.3-Astra low · 428K window · Context 98% left ⠈";
    assert_eq!(super::typed(Agent::Codex, s).as_deref(), Some(""));
    assert_eq!(
        (&footer(Agent::Codex, s)["model"], &footer(Agent::Codex, s)["win"]),
        (&json!("GPT-6.3-Astra"), &json!(428000.0))
    );
    assert_eq!(super::live(Some(Agent::Codex), s, &Waiting::default(), true), (Value::Null, Value::Null));
}

#[test]
fn agy_s_unknown_command_is_what_was_typed() {
    let s = format!("{RULE}\n> Unknown command: /modle\n{RULE}\n? for shortcuts    plan · Gemini Helium · low");
    assert_eq!(super::typed(Agent::Agy, &s).as_deref(), Some("/modle"));
}

/// Bug: a reply that quoted the hint read as work, and an image couldn't be attached.
#[test]
fn a_reply_that_quotes_the_interrupt_hint_is_not_work() {
    let foot = format!("{RULE}\n❯\n{RULE}\n  ? for shortcuts");
    for line in [
        "  Press esc to interrupt it.",
        "⏺ It says (3s · esc to interrupt)",
        "  • Working (3s • esc to interrupt)",
        "· a point…",
    ] {
        assert!(!working(&format!("⏺ Done\n{line}\n{foot}")) || line.starts_with('·'), "{line}");
    }
    assert!(working("• Working (1m 3s • esc to interrupt)\n\n› Ask Codex to do anything\n\n  gpt-6"));
}

/// Bug: after a compaction pi knows the window only, and the ring kept the old share.
#[test]
fn a_share_pi_doesn_t_know_yet_is_none() {
    let foot = |row: &str| footer(Agent::Pi, &format!("{RULE}\n\n{RULE}\n~/proj\n{row}"));
    let after = keep_context(
        foot("?/100k (auto)            gpt-6 • low"),
        &json!({"ctxPct": 91.0, "win": 100000.0, "model": "gpt-6"}),
    );
    assert_eq!(after, json!({"win": 100000.0, "model": "gpt-6", "effort": "low"}));
    // A model that doesn't think has no level.
    let plain = foot("↑1.2k ↓300 0.4%/428k (auto)            haiku-5");
    assert_eq!((&plain["model"], &plain["effort"], &plain["ctxPct"]), (&json!("haiku-5"), &Value::Null, &json!(0.4)));
    assert!(foot("0.4%/428k (auto)")["model"].is_null());
}

#[test]
fn agy_s_mode_is_not_a_part_of_its_model() {
    let s = format!("{RULE}\n>\n{RULE}\n? for shortcuts      auto · Orchestrator · Gemini Neon · high");
    assert_eq!(
        (&footer(Agent::Agy, &s)["model"], &footer(Agent::Agy, &s)["effort"]),
        (&json!("Orchestrator · Gemini Neon"), &json!("high"))
    );
}

/// Bug: with a dialog over a part of Codex's footer the ring fell and the button changed its name.
#[test]
fn a_dialog_over_the_footer_leaves_what_it_said() {
    let last = json!({"model": "GPT-6.1 Terra", "effort": "low", "ctxPct": 1.0, "win": 451000.0});
    assert_eq!(keep_covered(json!({"model": "gpt-6-luna"}), &last), last);
    assert_eq!(keep_covered(json!({"win": 1.0}), &Value::Null), json!({"win": 1.0}));
    let asked = keep_covered(json!({"remaining": 96.8, "win": 840000.0}), &last);
    assert_eq!((&asked["remaining"], &asked["win"], &asked["model"]), (&json!(96.8), &json!(840000.0), &last["model"]));
}

#[test]
fn a_panel_keeps_its_id_while_its_cursor_search_and_counters_move() {
    let id = |rows: &[&str]| Shown::panel(rows, "esc to close").json().1["id"].clone();
    let one = id(&["  Settings  Status   Config", "  ⌕ Search settings…", "    ↑ 20 more", "  ❯ Theme"]);
    assert_eq!(one, id(&["  Settings  Status   Config", "  ⌕ mod", "  ❯ Model"]));
    assert_eq!(id(&["Resume Session (3 of 12)"]), id(&["Resume Session (Current Folder)"]));
    assert!(one.is_string() && one != id(&["  Plugins"]));
    for title in ["↑ 3 more", "❯ 1. One", "Search: neon", "Type to search"] {
        assert!(id(&[title, "row"]).is_null(), "{title}");
    }
}

#[test]
fn what_is_typed_in_a_search_row() {
    for (row, text) in [
        ("  ⌕ Search settings…", ""),
        ("⌕ type to search", ""),
        ("  Search:", ""),
        ("  Search: neon", "neon"),
        ("⌕ mod", "mod"),
        ("  Type to filter themes...", ""),
        ("Search: type to filter...", ""),
    ] {
        assert_eq!(dialog::searched(row), Some(text), "{row}");
    }
    assert_eq!(dialog::searched("Researching"), None);
}

#[test]
fn pi_scroll_counts_only_models_and_preserves_the_cursor_across_wraps() {
    let list = |rows: &str| {
        format!(
            "{RULE}\nScope: all | scoped\ntab scope (all/scoped)\n\n>\n\n{rows}\n\n  Enter to select · Ctrl+S to set as default ·\nEscape/Ctrl+C to cancel\n{RULE}\n0.4%/428k (auto)  model • medium"
        )
    };
    let s = list("    Alpha (a long label)\n[provider]\n→   Beta\n    Gamma\n  (10/53)\n\n  Model Name: Beta");
    let p = live(Agent::Pi, &s).0;
    assert_eq!(labels(&p), ["Alpha (a long label) [provider]", "Beta", "Gamma"]);
    assert_eq!(
        (&p["sel"], &p["position"], &p["total"], &p["scope"]),
        (&json!(1), &json!(10), &json!(53), &json!(true))
    );
    assert_eq!(keys(Agent::Pi, &s, 0).unwrap(), ["up", "enter"]);
    for (at, above, below) in [("10/53", true, true), ("2/53", false, true), ("52/53", true, false)] {
        let p = live(Agent::Pi, &s.replace("10/53", at)).0;
        assert_eq!((&p["above"], &p["below"]), (&json!(above), &json!(below)), "{at}");
    }
    let (p, panel) = live(Agent::Pi, &list("  No matching models"));
    assert!(
        p.is_null()
            && panel["lines"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().trim() == "No matching models")
    );
}

#[test]
fn scroll_markers_are_not_choices_or_continuations() {
    let codex = "  Select Model and Effort\n\n↑\n  1. First      details\n› 2. Another    more detail\n↓\n\n  enter select · esc back";
    let agy = format!(
        "{RULE}\n>\n{RULE}\nSwitch Model\n  Search:\n\n  ↑ 4 more\n  First\n> Another\n  ↓ 2 more\n\n  Effort  ◂  ●━━━━◉────○ ▸\n             low  medium high\nKeyboard: ↑/↓ Navigate  enter Select  esc Go Back\n plan · Another · medium"
    );
    for (agent, s) in [(Agent::Codex, codex), (Agent::Agy, &agy)] {
        let p = live(agent, s).0;
        assert_eq!(labels(&p), ["First", "Another"], "{agent:?}");
        assert_eq!((&p["sel"], &p["above"], &p["below"]), (&json!(1), &json!(true), &json!(true)), "{agent:?}");
    }
}

/// Bug: a quote under a message's short rule, over an approval, read as the input box.
#[test]
fn a_quote_between_two_rules_is_not_agys_input_box() {
    let wide = "─".repeat(60);
    let ask = format!(
        "● It says:\n\n────────\n> hold on\n\n{wide}\nCommand\n{wide}\n\nRun this command?\n> 1. Yes\n  2. No\n\n  ↑/↓ Navigate\nesc to cancel"
    );
    assert_eq!(super::typed(Agent::Agy, &ask), None);
    let (p, n) = super::live(Some(Agent::Agy), &ask, &Waiting::default(), true);
    assert_eq!((labels(&p), n), (vec!["Yes", "No"], Value::Null));
}

/// An answer can have numbered lines of its own; without the call nothing tells them from answers, and
/// a guess would give another one.
#[test]
fn answers_that_do_not_count_up_are_not_guessed() {
    let list = |gutter: &str, cur: char| {
        let rows = ["1. Ship now:", "1. tag", "2. push", "2. Wait", "3. Neither", "4. Type something."];
        let row = |(i, r): (usize, &&str)| format!("{gutter}{} {r}", if i == 0 { cur } else { ' ' });
        rows.iter().enumerate().map(row).collect::<Vec<_>>().join("\n")
    };
    let foot = "/w\n1.2%/100k (auto)";
    let shown = [
        (
            Agent::Agy,
            format!(
                "Question\n{RULE}\n\nWhat now?\n\n{}\n\n  ↑/↓ Navigate · enter Select · esc Skip\nesc to cancel",
                list("", '>')
            ),
        ),
        (
            Agent::Claude,
            format!(
                "{RULE}\n  Ask · Release\n\n  │ What now?\n{}\n\n  ↑/↓ to navigate · enter to select · esc to cancel",
                list("  ", '❯')
            ),
        ),
        (
            Agent::Pi,
            format!(
                "{RULE}\n\n  Release\n\n What now?\n\n{}\n\n{RULE}\n\n  5. Chat about this\n\n Enter to select · ↑/↓ to navigate · Esc to cancel\n{foot}",
                list("", '❯')
            ),
        ),
        (
            Agent::Pi,
            format!(
                "{RULE}\n What now?\n\n{}\n\n ↑↓ navigate • Enter select • Esc cancel\n{RULE}\n{foot}",
                list("", '>')
            ),
        ),
        (
            Agent::Pi,
            format!(
                "{RULE}\n\n What now?\n\n{}\n   Other (type an answer)\n\n ↑↓ navigate  enter select  escape/ctrl+c cancel\n\n{RULE}\n{foot}",
                list(" ", '→').replace("\n   4. Type something.", "")
            ),
        ),
        (
            Agent::Codex,
            format!(
                "› go\n\n\n  Question 1/1 (1 unanswered)\n  What now?\n\n{}\n\n  tab to add notes | enter to submit answer | esc to interrupt",
                list("  ", '›')
            ),
        ),
    ];
    let whole = ["1. tag\n", "2. push\n"];
    for (agent, s) in shown {
        let (p, n) = live(agent, &s);
        assert!(p["stuck"].is_string() || !n.is_null(), "{s}\n{p}");
        // The same list without them can be answered.
        let plain: Vec<&str> = s.lines().filter(|l| !whole.iter().any(|w| l.trim() == w.trim())).collect();
        let (p, _) = live(agent, &plain.join("\n"));
        assert!(
            p["stuck"].is_null() && labels(&p)[..3] == ["Ship now:", "Wait", "Neither"],
            "{}\n{p}",
            plain.join("\n")
        );
    }
}
