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
        log.tool(Some(id), "Read", id, "", changed);
    }
    let pic = json!([{"type":"image","source":{"type":"base64","data":PNG}}]);
    let text = "more than forty lines of output\n".repeat(100);
    log.result(Some("b"), false, &text, &pic, changed);
    log.settle(Some("a"), true, "x", changed);
    let entry = log.entries[0].json(0);
    assert!(entry["images"].is_null());
    assert!(entry["tools"][0]["images"].is_null());
    assert_eq!(entry["tools"][1]["images"].as_array().map(Vec::len), Some(1));
    assert_eq!(entry["tools"][1]["o"], text.trim());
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
