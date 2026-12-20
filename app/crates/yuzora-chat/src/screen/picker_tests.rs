use super::*;

#[test]
fn direct_context_indicators_do_not_require_a_command_or_consume_quota_percentages() {
    let agy = "──────────────\n>\n────────────── ctx 5% ──\n? for shortcuts    plan · Gemini Helium · low";
    assert_eq!(footer(agy)["statusLeft"], 95.0);
    let next = footer(&agy.replace("5%", "100%"));
    assert_eq!(keep_context(next, &footer(agy))["statusLeft"], 0.0);
    let claude = "──────────────\n❯ \n──────────────\n ✦ Opus 5.5 · ◕ ━━━╍╍ 51% · ↯ 9 t/s · 7d ━━━━╍ 83%|5d";
    assert_eq!(footer(claude)["statusLeft"], 51.0);
    assert_eq!(footer(&claude.replace("51%", "51%|428k"))["win"], 428000.0);
    for (text, left) in [("Context 76% left", 76.0), ("ctx 3% used", 97.0), ("0% context remaining", 0.0)] {
        assert_eq!(footer(&format!("──────────────\n❯\n──────────────\n {text} · 7d 80%"))["statusLeft"], left);
    }
    for s in [
        "──────────────\n❯ ctx 9% used\n──────────────\n ✦ Opus · 7d ━━━ 80% · 5h 40%",
        "ctx 40% used\n──────────────\n>\n──────────────\n plan · Test · low",
        "──────────────\n>\n────────────── ctx 105% ──",
        "──────────────\n>\n──────────────\n ✦ Opus · ◕ ━━━ · 7d 60%",
        "──────────────\n>\n──────────────\n Up to 30% off · 7d 90% left",
    ] {
        assert!(footer(s)["statusLeft"].is_null(), "{s}");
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
    let panel = live(agy).1;
    assert_eq!(panel["remaining"], 96.8);
    assert!(!panel.to_string().contains("Skills"));
    assert_eq!(footer(agy)["win"], 840000.0);
    let report = footer(agy);
    let closed = keep_context(json!({"model":"Test","effort":"medium"}), &report);
    assert_eq!(closed["remaining"], 96.8);
    assert!(keep_context(json!({"model":"Other"}), &closed)["remaining"].is_null());
    let claude = "❯ /context\n  ⎿  Context usage\n     ⛀ ⛀   91.3k/428k tokens (21%)\n     ⛶ Free space: 303.7k (71%)\n     ⛝ Autocompact buffer: 33k (8%)\n──────────────\n❯\n──────────────\n  ✦ Sonnet · 7d 84%";
    assert_eq!(footer(claude)["remaining"], 71.0);
    assert_eq!(footer(claude)["win"], 428000.0);
    assert!(footer(&claude.replace("❯ /context", "❯ explain this"))["remaining"].is_null());
}

#[test]
fn a_sign_in_dialog_is_never_an_approval_or_a_composer() {
    let login = "Choose how you want to use Codex.\n> 1. Sign in with ChatGPT\n  2. Sign in with Device Code\n Press enter to continue";
    let (p, panel) = live(login);
    assert!(p.is_null());
    assert_eq!(panel, json!({"auth":true}));
    let logged_out = "───────────────\n❯\n───────────────\n  ⏵⏵ auto mode on\n    Not logged in · run /login";
    assert_eq!(live(logged_out).1, json!({"auth":true}));
    assert!(live("❯ Explain Not logged in · run /login").1.is_null());
    let empty = "Scope: all | scoped\n> system\n  No matching models\n  Enter to select · Ctrl+S to set as default · Escape/Ctrl+C to cancel";
    assert!(!live(empty).1.is_null());
}

// Menus shown in a split (54-column) terminal. The same model may expose
// different levels, and different keys can change global defaults.
#[test]
fn effort_tracks_use_the_live_marker_and_the_session_key() {
    let claude = "  Effort\n      Faster                         Smarter\n      ──────────▲───────────────────────────────\n      low     medium     high     xhigh      max\n  ←/→ to adjust · s to use this session only · enter\n  to save · esc to cancel";
    let p = live(claude).0;
    assert_eq!(p["selector"], "effort");
    assert_eq!(p["options"], json!(["low", "medium", "high", "xhigh", "max"]));
    assert_eq!(p["sel"], 1);
    let req = json!({"prompt": p, "answer": 3});
    assert_eq!(crate::answer_keys(&req, claude).unwrap(), json!(["right", "right", "s"]));
    assert!(crate::answer_keys(&req, &claude.replace('▲', "─")).is_err());

    // A hidden terminal can retain the grid width it had before a split.
    // Claude uses the extra columns for the separate Ultracode shortcut.
    let wide = claude.replace("─────\n", "─────      Ultracode  off\n").replace("max\n", "max      tab to toggle\n");
    let menu = live(&wide).0;
    assert_eq!(menu["options"], p["options"]);
    assert_eq!(menu["sel"], p["sel"]);
    assert!(crate::answer_keys(&json!({"prompt":menu,"answer":5}), &wide).is_err());

    let agy = "Set Effort\n  ◂        ●━━━━━━━━━━━━━━◉──────────────○        ▸\n          low          medium          high\nKeyboard: ←/→ Effort  enter Select  esc Go Back\n plan · Model · medium";
    let p = live(agy).0;
    assert_eq!(p["options"], json!(["low", "medium", "high"]));
    assert_eq!(crate::answer_keys(&json!({"prompt": p, "answer": 0}), agy).unwrap(), json!(["left", "enter"]));
}

#[test]
fn models_and_efforts_are_not_generic_permissions_or_questions() {
    let codex = "  Select Model and Effort\n\n› 1. Model A (current)  For the\n                        latest work\n  2. Model B            Faster\n↓\n  enter select · esc back";
    let p = live(codex).0;
    assert_eq!(p["selector"], "model");
    assert_eq!(p["sel"], 0);
    assert_eq!(p["options"].as_array().unwrap().len(), 2);
    assert!(p["options"][0].as_str().unwrap().ends_with("latest work"));
    assert_eq!(p["more"], true);
    let levels = "  Select Reasoning Level for A\n  1. Low\n› 2. More reasoning… (current)\n  enter select · esc back";
    let p = live(levels).0;
    assert_eq!((p["selector"].as_str(), p["sel"].as_u64()), (Some("effort"), Some(1)));
    let advanced = "  Advanced Reasoning\n  ⚠ Consumes usage limits faster\n› 1. Max (current)  For difficult problems\n  2. Ultra          For demanding work\n  enter default · s session · esc back";
    let p = live(advanced).0;
    assert_eq!(p["selector"], "effort");
    assert_eq!(crate::answer_keys(&json!({"prompt": p, "answer": 1}), advanced).unwrap(), json!(["down", "s"]));
    assert!(p["note"].as_str().unwrap().contains("usage"));
    let agy = "Switch Model\n  Search:\n          ────────────────────\n\n  Alpha\n> Beta (current)\n\n  Effort  ◂  ●━━━━◉────○ ▸\n             low  medium high\nKeyboard: ↑/↓ Navigate  ←/→ Effort  enter Select\n  esc Go Back\n plan · Beta · medium";
    let p = live(agy).0;
    assert_eq!(p["selector"], "model");
    assert_eq!(p["options"], json!(["Alpha", "Beta (current)"]));
    let claude = "  Select model\n  Your pick is the default for new sessions.\n    1.  Default  Model A\n  ❯ 2.  Other ✔  Fast\n    ▸   More models\n  ◐ Medium effort (default) ←/→ to adjust\n  s to use this session only · enter to save · esc\n  to cancel";
    let p = live(claude).0;
    assert_eq!(p["selector"], "model");
    assert_eq!(p["sel"], 1);
    assert_eq!(p["options"].as_array().unwrap().len(), 3);
    assert_eq!(crate::answer_keys(&json!({"prompt": p, "answer": 0}), claude).unwrap(), json!(["up", "s"]));
    assert!(
        live(&format!("{codex}\n› Ask Codex to do anything\n  Model · 128K window · Context 70% left")).0.is_null()
    );
}

#[test]
fn pi_arrow_and_current_check_are_independent() {
    for (heading, kind) in [("Thinking Level", "effort"), ("Scope: all | scoped", "model")] {
        let s = format!(
            "─────────────\n{heading}\n\n>\n\n  ✓ one     First\n→   two     Second\n    three   Third\n\n  Enter to select · Ctrl+S to set as default ·\nEscape/Ctrl+C to cancel\n──────────────\n0.4%/428k (auto)  model • medium"
        );
        let p = live(&s).0;
        assert_eq!(p["selector"], kind);
        assert_eq!(p["sel"], 1);
        assert_eq!(p["options"].as_array().unwrap().len(), 3);
        assert_eq!(crate::answer_keys(&json!({"prompt": p, "answer": 0}), &s).unwrap(), json!(["up", "enter"]));
    }
}

#[test]
fn wrapped_context_ignores_the_weekly_quota() {
    let s = "› Ask Codex to do anything\n  GPT-6.3-Astra max fast · 428K window · Context 98%\n  left · weekly 92% left\n  ← for agents";
    assert_eq!(usage(s), json!({"ctxPct":2.0,"win":428000.0}));
    assert_eq!(footer(s)["model"], "GPT-6.3-Astra");
    assert_eq!(footer(s)["effort"], "max");
    let rules = "─────────────\n\n─────────────";
    assert_eq!(footer(&format!("{rules}\n 0.4%/428k (auto)  model • medi"))["effort"], "medium");
    assert_eq!(
        footer(&format!("{rules}\n ? for shortcuts      plan · Claude Sonnet 5.5 · medium"))["model"],
        "Claude Sonnet 5.5"
    );
    assert_eq!(footer(&format!("{rules}\n ✦ Haiku 5.5 · 7d ━━ 84%"))["model"], "Haiku 5.5");
}
