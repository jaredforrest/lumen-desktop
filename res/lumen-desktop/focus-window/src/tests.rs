use super::*;
use capture::{capture_window, captured_action, captured_node, layout_hover};
use fullscreen::fullscreen_exit_command;
use serde_json::json;
mod visibility;
#[test]
fn fullscreen_exit_uses_the_outputs_visible_window_without_menu_export() {
    let mut shown = window(17, "Visible");
    shown["fullscreen_mode"] = json!(1);
    let mut hidden = window(18, "Hidden");
    hidden["fullscreen_mode"] = json!(1);
    let value = json!({"type":"root","nodes":[{"type":"workspace","name":"1","nodes":[shown]},
                {"type":"workspace","name":"2","nodes":[hidden]}]});
    let outputs = json!([{"name":"display","active":true,"current_workspace":"1"}]);
    assert_eq!(
        fullscreen_exit_command(&value, &outputs, "display")
            .unwrap()
            .as_deref(),
        Some("[con_id=17] fullscreen disable")
    );
    assert!(fullscreen_exit_command(&value, &outputs, "missing").is_err());
}
#[test]
fn captured_controls_refuse_replacement_without_title_retargeting() {
    let mut original = window(17, "Document");
    original["foreign_toplevel_identifier"] = json!("0123456789abcdef0123456789abcdef");
    let capture = capture_window(&tree(vec![original.clone()], "1"), "writer", "Document").unwrap();
    let mut renamed = original.clone();
    renamed["name"] = json!("Renamed");
    assert!(captured_node(&tree(vec![renamed], "1"), &capture).is_ok());
    let mut replaced = original.clone();
    replaced["foreign_toplevel_identifier"] = json!("fedcba9876543210fedcba9876543210");
    assert!(captured_node(&tree(vec![replaced], "1"), &capture).is_err());
    let mut reused = original.clone();
    reused["pid"] = json!(999);
    assert!(captured_node(&tree(vec![reused], "1"), &capture).is_err());
    assert!(
        capture_window(
            &tree(vec![original.clone(), original], "1"),
            "writer",
            "Document"
        )
        .is_err()
    );
    assert_eq!(
        captured_action(&capture, "top-left").unwrap(),
        "[con_id=17] lumen_window top-left"
    );
    assert!(captured_action(&capture, "close; exec injected").is_err());
}
#[test]
fn green_hover_anchor_uses_live_native_frame_and_client_offset() {
    let mut node = window(17, "Document");
    node["foreign_toplevel_identifier"] = json!("0123456789abcdef0123456789abcdef");
    node["rect"] = json!({"x":-100,"y":20});
    node["window_rect"] = json!({"x":2,"y":32});
    let capture = capture_window(&tree(vec![node.clone()], "1"), "writer", "Document").unwrap();
    let payload = layout_hover(&node, &capture, 60.0, 30.0).unwrap();
    assert_eq!(payload["x"], -38.0);
    assert_eq!(payload["y"], 82.0);
    assert_eq!(payload["capture"], capture);
    assert!(layout_hover(&node, &capture, f64::NAN, 0.0).is_err());
    assert!(layout_hover(&json!({}), &capture, 0.0, 0.0).is_err());
}
fn window(id: i64, title: &str) -> Value {
    json!({"id": id, "type": "con", "pid": id+100, "app_id":"writer", "name":title, "focused":false})
}
fn tree(nodes: Vec<Value>, workspace: &str) -> Value {
    json!({"type":"root","nodes":[{"type":"workspace","name":workspace,"nodes":nodes}]})
}
#[test]
fn exact_identity_actions_and_ambiguity() {
    let hostile = "\"; kill; [app_id=.*]";
    assert_eq!(
        focus_command(
            &tree(vec![window(17, hostile)], "1"),
            "writer",
            hostile,
            None
        )
        .unwrap()
        .as_deref(),
        Some("[con_id=17] focus")
    );
    assert_eq!(
        focus_command(
            &tree(vec![window(17, "Document")], "__i3_scratch"),
            "writer",
            "Document",
            None
        )
        .unwrap()
        .as_deref(),
        Some("[con_id=17] scratchpad show, focus")
    );
    assert_eq!(
        focus_command(
            &tree(vec![window(17, "Document")], "1"),
            "writer",
            "Document",
            Some("close")
        )
        .unwrap()
        .as_deref(),
        Some("[con_id=17] lumen_window close")
    );
    assert!(
        focus_command(
            &tree(vec![window(17, "Document"), window(18, "Document")], "1"),
            "writer",
            "Document",
            None
        )
        .unwrap_err()
        .contains("ambiguous")
    );
}
#[test]
fn modal_child_only_redirects_activation() {
    let parent = window(17, "Document");
    let mut child = window(18, "Find");
    child["lumen_relationships"] =
        json!({"version":1,"parent_supported":true,"parent":17,"modal":true});
    let fixture = tree(vec![parent, child], "1");
    assert_eq!(
        focus_command(&fixture, "writer", "Document", None)
            .unwrap()
            .as_deref(),
        Some("[con_id=18] focus")
    );
    assert_eq!(
        focus_command(&fixture, "writer", "Document", Some("close"))
            .unwrap()
            .as_deref(),
        Some("[con_id=17] lumen_window close")
    );
}
#[test]
fn option_parser_rejects_unsupported_actions_and_missing_values() {
    assert!(
        validate_options(&[
            "writer".into(),
            "Document".into(),
            "--action".into(),
            "kill; exec bad".into()
        ])
        .is_err()
    );
    assert!(validate_options(&["writer".into(), "Document".into(), "--action".into()]).is_err());
    assert!(titles(&json!("Document")).is_err());
}
