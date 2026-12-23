use crate::agent::Agent;
use crate::chat::{Kind, Log};
use serde_json::{Value, json};

fn feed(agent: Agent, events: &[Value]) -> Log {
    let mut log = Log::default();
    for event in events {
        let mut changed = vec![];
        agent.feed(&mut log, &event.to_string(), "/test", &mut changed);
        assert!(changed.iter().all(|&i| i < log.entries.len()));
    }
    log
}

#[test]
fn codex_skills_follow_the_session_without_exposing_roots_or_trusting_chat_text() {
    let catalog = "### Available skills\n- pkg:lint: Check (file: r2/lint/SKILL.md)\n- pr: (file: r0/pr/SKILL.md)\n- pr: Duplicate (file: r1/pr/SKILL.md)\n- bad name: No (file: /tmp/SKILL.md)\n### More\n- ignore: (file: r1/no/SKILL.md)";
    let message = |role, text| json!({"type":"response_item","payload":{"type":"message","role":role,"content":[{"type":"input_text","text":text}]}});
    for role in ["user", "assistant", "system"] {
        assert!(feed(Agent::Codex, &[message(role, catalog)]).codex_skills.is_none());
    }
    let developer = message("developer", "### Available skills\n- old: (file: r0/old/SKILL.md)");
    assert_eq!(feed(Agent::Codex, std::slice::from_ref(&developer)).codex_skills.unwrap()[0]["name"], "old");
    let state = json!({"type":"world_state","payload":{"state":{"host_skills":{"body":catalog}}}});
    let log = feed(Agent::Codex, &[developer, state, message("developer", "### Available skills\n(no catalog)")]);
    assert_eq!(json!(log.codex_skills), json!([{"name":"pkg:lint","desc":"Check"},{"name":"pr","desc":""}]));
    assert!(log.entries.is_empty());
}

const PNG: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAEUlEQVR4nGMUMgn7z8DAwAAACQ0BnfdmzRUAAAAASUVORK5CYII=";

#[test]
fn agy_uploads_are_local_to_one_conversation_and_expire_with_it() {
    use base64::Engine as _;
    let root = std::env::temp_dir().join(crate::random_hex(12));
    let folder = root.join(".user_uploaded");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("uploaded_media_0_123.png");
    let bytes = base64::engine::general_purpose::STANDARD.decode(PNG).unwrap();
    std::fs::write(&file, &bytes).unwrap();
    let media = |path| json!({"mime_type":"image/png", "uri":path});
    let event = json!({"type":"USER_INPUT","content":"View","media":[media(file.clone()),media(root.join("other.png")),
        media(folder.join("../uploaded_media_other.png")), media(folder.join("other.png"))]});
    let mut log = Log::default();
    assert!(feed(Agent::Agy, std::slice::from_ref(&event)).entries[0].json(0)["images"].is_null());
    log.uploads = Some(folder.clone());
    Agent::Agy.feed(&mut log, &event.to_string(), "", &mut Vec::new());
    let v = log.entries[0].json(0);
    assert_eq!(v["images"].as_array().unwrap().len(), 1);
    let key = v["images"][0].as_str().unwrap();
    assert_eq!(crate::image_bytes(key).as_deref(), Some(bytes.as_slice()));
    #[cfg(unix)]
    {
        let other = root.join("other.png");
        std::fs::rename(&file, &other).unwrap();
        std::os::unix::fs::symlink(&other, &file).unwrap();
        assert!(crate::image_bytes(key).is_none());
    }
    drop(log);
    assert!(crate::image_bytes(key).is_none());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_markdown_preview_is_bounded_to_the_current_local_workspace() {
    use base64::Engine as _;
    let root = std::env::temp_dir().join(crate::random_hex(12));
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let data = base64::engine::general_purpose::STANDARD.decode(PNG).unwrap();
    std::fs::write(work.join("tiny.png"), &data).unwrap();
    std::fs::write(root.join("private.png"), &data).unwrap();
    let mut log = Log::default();
    log.workspace = Some(work.clone());
    let message =
        "Look at the chart.\n\n![Chart](tiny.png)\n\n![Private](../private.png)\n\n```md\n![Literal](x.png)\n```";
    log.append(Kind::Assistant, message, &mut vec![]);
    let row = log.entries[0].json(0);
    assert_eq!(row["images"].as_array().map(Vec::len), Some(1));
    let id = row["images"][0].as_str().unwrap();
    assert_eq!(crate::image_bytes(id).as_deref(), Some(data.as_slice()));
    let text = row["t"].as_str().unwrap();
    assert!(text.contains("![Private]") && text.contains("![Literal]") && !text.contains("![Chart]"));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&root, work.join("alias")).unwrap();
        log.append(Kind::Assistant, "![escape](alias/private.png)", &mut vec![]);
        let v = log.entries[0].json(0);
        assert!(crate::image_bytes(v["images"][1].as_str().unwrap()).is_none());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn photos_are_references_not_transcript_or_socket_sized_data_urls() {
    let source = json!({"type":"base64","media_type":"image/png","data":PNG});
    for (agent, line) in [
        (Agent::Claude, json!({"type":"user","message":{"role":"user","content":[{"type":"image","source":source}]}})),
        (
            Agent::Codex,
            json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_image","image_url":format!("data:image/png;base64,{PNG}")}]}}),
        ),
        (
            Agent::Pi,
            json!({"type":"message","message":{"role":"user","content":[{"type":"image","mimeType":"image/png","data":PNG}]}}),
        ),
        (Agent::Agy, json!({"type":"USER_INPUT","content":[{"inlineData":{"mimeType":"image/png","data":PNG}}]})),
    ] {
        let log = feed(agent, &[line]);
        assert_eq!(log.entries.len(), 1, "{agent:?}");
        let entry = log.entries[0].json(0);
        assert_eq!(entry["k"], "user");
        assert!(!entry.to_string().contains(PNG));
        assert_eq!(entry["images"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn codex_internal_image_wrappers_never_leak_the_clipboard_path() {
    let log = feed(
        Agent::Codex,
        &[json!({"type":"response_item","payload":{
            "type":"message","role":"user","content":[
                {"type":"input_text","text":"<image name=\"[Image #1]\" path=\"/private/test.png\">"},
                {"type":"input_image","image_url":format!("data:image/png;base64,{PNG}")},
                {"type":"input_text","text":"</image>"},
                {"type":"input_text","text":"[Image #1] Review this. <image> is a literal tag."}],
            "internal_chat_message_metadata_passthrough":{"content_item_kinds":["user.text","user.image","user.text","user.text"]}
        }})],
    );
    assert_eq!(log.entries[0].text, "[Image #1] Review this. <image> is a literal tag.");
}

#[test]
fn answers_and_tools_keep_their_images_but_never_load_arbitrary_urls() {
    let pic = json!({"type":"image","source":{"type":"base64","data":PNG}});
    let log = feed(
        Agent::Claude,
        &[
            json!({"type":"assistant","message":{"content":[{"type":"text","text":"Preview"},pic,{"type":"tool_use","name":"Read","id":"a"}]}}),
            json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","content":[pic]}]}}),
        ],
    );
    assert_eq!(log.entries.len(), 2);
    assert_eq!(log.entries[0].text, "Preview");
    assert_eq!(log.entries[1].kind, Kind::Tools);
    assert_eq!(log.entries[0].json(0)["images"].as_array().map(Vec::len), Some(1));
    assert_eq!(log.entries[1].json(1)["tools"][0]["images"].as_array().map(Vec::len), Some(1));
    let log = feed(
        Agent::Codex,
        &[json!({"type":"response_item","payload":{"type":"message","role":"user","content":[
            {"type":"input_image","image_url":"file:///private/other.png"},
            {"type":"input_image","image_url":"https://invalid.test/tracker"},
            {"type":"input_image","image_url":"data:image/png;base64,PHN2Zy8+"},
            {"type":"input_text","text":"hello"}
        ]}})],
    );
    assert_eq!(log.entries[0].json(0), json!({"i":0,"k":"user","t":"hello"}));
}

#[test]
fn parallel_tool_results_keep_long_output_and_images_on_the_right_call() {
    let mut log = Log::default();
    let changed = &mut Vec::new();
    for id in ["a", "b"] {
        log.tool(Some(id), "Read", "", changed);
    }
    let pic = json!([{"type":"image","source":{"type":"base64","data":PNG}}]);
    let text = "more than forty lines of output\n".repeat(100);
    log.result(Some("b"), false, &text, &pic, changed);
    log.settle(Some("a"), true, "x", changed);
    let entry = log.entries[0].json(0);
    assert!(entry["images"].is_null());
    assert!(entry["tools"][0]["images"].is_null());
    assert_eq!(entry["tools"][1]["images"].as_array().map(Vec::len), Some(1));
    // The text itself is asked for when a row is opened.
    assert_eq!(entry["tools"][1]["has"], json!({"d": false, "o": true, "images": true}));
    assert_eq!(entry["tools"][1]["result"], "100 lines");
    assert_eq!(log.whole(0, 1).unwrap()["o"], text.trim());
}

#[test]
fn checkpoints_cover_the_four_formats_and_collapse_the_boundary_and_summary() {
    for (agent, events) in [
        (
            Agent::Claude,
            vec![
                json!({"type":"system","subtype":"compact_boundary"}),
                json!({"type":"user","message":{"content":"Summary"},"isCompactSummary":true}),
            ],
        ),
        (
            Agent::Codex,
            vec![
                json!({"type":"event_msg","payload":{"type":"context_compacted"}}),
                json!({"type":"compacted","payload":{"message":"Summary","replacement_history":["private"]}}),
            ],
        ),
        (Agent::Pi, vec![json!({"type":"compaction"})]),
        (Agent::Agy, vec![json!({"type":"CHECKPOINT","content":"Summary"})]),
    ] {
        let log = feed(agent, &events);
        assert_eq!(log.entries.len(), 1, "{agent:?}");
        assert_eq!(log.entries[0].kind, Kind::Checkpoint);
        if agent != Agent::Pi {
            assert_eq!(log.entries[0].text, "Summary");
        }
    }
}

/// What a row of the tool list shows, and that its text is left out until the row is opened.
#[test]
fn a_tool_row_says_what_it_does_what_came_of_it_and_how_long_it_took() {
    let at = |s: &str| format!("2026-12-22T16:00:{s}Z");
    let ms = |s: &str| crate::chat::utc_ms(&at(s)).unwrap();
    let log = feed(
        Agent::Claude,
        &[
            json!({"type":"user","timestamp":at("00.000"),"message":{"content":"go"}}),
            json!({"type":"assistant","timestamp":at("02.500"),"message":{"content":[{"type":"thinking","thinking":"Look first."}]}}),
            json!({"type":"assistant","timestamp":at("03.000"),"message":{"content":[
                {"type":"tool_use","id":"a","name":"Bash","input":{"command":"ls\nwc -l x","description":"List"}},
                {"type":"tool_use","id":"b","name":"Read","input":{"file_path":"/tmp/x"}},
                {"type":"tool_use","id":"c","name":"mcp__graph__search_code","input":{"q":"x","n":2}}]}}),
            json!({"type":"user","timestamp":at("04.250"),"message":{"content":[
                {"type":"tool_result","tool_use_id":"a","content":"one\ntwo"},
                {"type":"tool_result","tool_use_id":"b","content":"No such file\nat /tmp","is_error":true}]}}),
        ],
    );
    let thought = log.entries[1].json(1);
    assert_eq!((&thought["t0"], &thought["t1"]), (&json!(ms("00.000")), &json!(ms("02.500"))));
    let entry = log.entries[2].json(2);
    let row = |i: usize, keys: [&str; 7]| keys.map(|k| entry["tools"][i][k].clone());
    let keys = ["kind", "run", "done", "s", "result", "t0", "t1"];
    let (t0, t1) = (ms("03.000"), ms("04.250"));
    assert_eq!(json!(row(0, keys)), json!(["run", "Running", "Ran", "ok", "2 lines", t0, t1]));
    assert_eq!(json!(row(1, keys)), json!(["read", "Reading", "Read", "err", "No such file", t0, t1]));
    assert_eq!(json!(row(2, keys)), json!(["other", "Using search code", "Used search code", "run", null, t0, null]));
    assert_eq!(entry["tools"][0]["has"], json!({"d": true, "o": true, "images": false}));
    assert!(entry["tools"].as_array().unwrap().iter().all(|t| t["d"].is_null() && t["o"].is_null()));
    assert_eq!(log.whole(2, 0), Some(json!({"d": "ls\nwc -l x", "o": "one\ntwo", "images": []})));
    assert_eq!((log.whole(2, 9), log.whole(9, 0)), (None, None));
}
