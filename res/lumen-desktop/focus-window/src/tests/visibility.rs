use super::*;
#[test]
fn mru_hide_and_restore() {
    let mut first = window(17, "First");
    first["lumen_state"] = json!({"version":1,"hidden":true,"restore_workspace":"1"});
    let mut second = window(18, "Second");
    second["lumen_state"] =
        json!({"version":1,"hidden":true,"minimised":true,"restore_workspace":"1"});
    let fixture = tree(vec![first, second], "__i3_scratch");
    let order = ["Second".to_string(), "First".to_string()];
    assert_eq!(
        app_focus_command(&fixture, "writer", &order, true)
            .unwrap()
            .as_deref(),
        Some(
            "[con_id=17] lumen_window unhide; [con_id=18] lumen_window unhide; [con_id=18] scratchpad show, focus"
        )
    );
    assert_eq!(
        visibility_command(&fixture, "writer", &order, "hide")
            .unwrap()
            .as_deref(),
        Some("[con_id=17] lumen_window hide; [con_id=18] lumen_window hide")
    );
}
#[test]
fn focused_fallback_and_xwayland_identity() {
    let mut focused = window(17, "Document");
    focused["focused"] = json!(true);
    assert_eq!(
        focus_command(
            &tree(vec![focused, window(18, "Document")], "1"),
            "writer",
            "Document",
            None
        )
        .unwrap(),
        None
    );
    let mut xwayland = window(19, "Document");
    xwayland["app_id"] = Value::Null;
    xwayland["window_properties"] = json!({"class":"writer"});
    assert_eq!(
        focus_command(&tree(vec![xwayland], "1"), "writer", "Document", None)
            .unwrap()
            .as_deref(),
        Some("[con_id=19] focus")
    );
}
#[test]
fn no_space_switch_and_duplicate_titles() {
    let mut current = window(17, "Current");
    current["focused"] = json!(true);
    let fixture = json!({"type":"root","nodes":[{"type":"workspace","name":"1","nodes":[current]},
                {"type":"workspace","name":"2","nodes":[window(18,"Other")]}]});
    let order = ["Other".to_string(), "Current".to_string()];
    assert_eq!(
        app_focus_command(&fixture, "writer", &order, false).unwrap(),
        None
    );
    assert_eq!(
        app_focus_command(&fixture, "writer", &order, true)
            .unwrap()
            .as_deref(),
        Some("[con_id=18] focus")
    );
    assert_eq!(
        app_focus_command(&fixture, "writer", &["Other".into()], false).unwrap(),
        None
    );
    assert!(
        app_focus_command(
            &tree(vec![window(17, "Document"), window(18, "Document")], "1"),
            "writer",
            &["Document".into()],
            true
        )
        .unwrap_err()
        .contains("ambiguous")
    );
}
#[test]
fn hide_others_rejects_unsupported_compositor() {
    let mut target = window(17, "Document");
    target["lumen_state"] = json!({"version":1});
    let mut other = window(18, "Other");
    other["app_id"] = json!("other");
    other["lumen_state"] = json!({"version":1});
    let fixture = tree(vec![target, other], "1");
    assert_eq!(
        visibility_command(&fixture, "writer", &["Document".into()], "hide-others")
            .unwrap()
            .as_deref(),
        Some("[con_id=18] lumen_window hide")
    );
    assert!(
        visibility_command(
            &tree(vec![window(17, "Document")], "1"),
            "writer",
            &["Document".into()],
            "hide"
        )
        .unwrap_err()
        .contains("independent application hiding")
    );
}
