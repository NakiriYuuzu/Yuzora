//! The mods the chat ships with.

#[test]
fn the_chat_and_its_pane_share_one_header() {
    assert_eq!(
        include_str!("../../../defaults/mods/yuzora-chat/header.js"),
        include_str!("../../../defaults/mods/yuzora-chat-pane/header.js"),
        "copy defaults/mods/yuzora-chat/header.js to yuzora-chat-pane"
    );
}
