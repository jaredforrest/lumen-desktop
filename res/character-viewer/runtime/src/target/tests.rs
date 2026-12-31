use super::*;
use serde_json::json;
#[test]
fn finds_exact_focused_container() {
    let tree = json!({"type":"root","nodes":[{"type":"workspace","nodes":[
            {"type":"con","id":5,"focused":false},{"type":"con","id":8,"focused":true}]}]});
    assert_eq!(focused(&tree).unwrap()["id"], 8);
}
#[test]
fn captures_focused_floating_application() {
    let tree = json!({"type":"root","floating_nodes":[{"type":"floating_con","id":12,
            "app_id":"org.quickshell","focused":true}]});
    assert_eq!(focused(&tree).unwrap()["id"], 12);
}
#[test]
fn viewer_workspace_uses_own_workspace_rect() {
    let tree = json!({"type":"root","nodes":[{"type":"workspace","rect":{"x":100,"y":20,"width":700,"height":400},
            "floating_nodes":[{"type":"con","app_id":"lumen-character-viewer","id":7,
                    "rect":{"x":900,"y":300,"width":352,"height":402}}]}]});
    let (viewer, area) = picker_workspace(&tree, "lumen-character-viewer", None).unwrap();
    assert_eq!(viewer["id"], 7);
    assert_eq!(area.unwrap()["x"], 100);
}
#[test]
fn narrow_caret_target_hides_expanded_panes() {
    let area = json!({"width":900,"height":410});
    let target = json!({"rect":{"width":500}});
    assert_eq!(
        dimensions_for(&area, Some(&target), true, true),
        Dimensions {
            width: 476,
            height: 410,
            sidebar: false,
            details: false
        }
    );
    assert_eq!(
        dimensions_for(&area, None, true, false),
        Dimensions {
            width: 740,
            height: 410,
            sidebar: true,
            details: true
        }
    );
}
#[test]
fn chromium_policy_is_scoped_to_app_identity() {
    assert!(browser_target(&json!({"app_id":"brave-browser"})));
    assert!(browser_target(
        &json!({"window_properties":{"class":"ChatGPT"}})
    ));
    assert!(!browser_target(&json!({"app_id":"terminal"})));
}
#[test]
fn exact_recheck_precedes_literal_keyboard_dispatch() {
    let target = json!({"type":"con","id":8,"app_id":"terminal"});
    let mut calls = Vec::new();
    insert_with("🦀", Some(&target), false, |command, args| {
        calls.push((
            command.to_owned(),
            args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>(),
        ));
        if args == ["-r", "-t", "get_tree"] {
            Ok(serde_json::to_vec(&json!({"type":"con","id":8,"focused":true})).unwrap())
        } else {
            Ok(Vec::new())
        }
    })
    .unwrap();
    assert_eq!(
        calls[0],
        ("swaymsg".into(), vec!["[con_id=8] focus".into()])
    );
    assert_eq!(
        calls[2],
        (
            "wtype".into(),
            vec!["-s", "100", "-d", "10", "--", "🦀"]
                .into_iter()
                .map(String::from)
                .collect()
        )
    );
}
#[test]
fn replaced_target_never_receives_text() {
    let target = json!({"type":"con","id":8,"app_id":"brave-browser"});
    let mut calls = Vec::new();
    let result = insert_with("🦀", Some(&target), false, |command, args| {
        calls.push(command.to_owned());
        if args == ["-r", "-t", "get_tree"] {
            Ok(serde_json::to_vec(&json!({"type":"con","id":9,"focused":true})).unwrap())
        } else {
            Ok(Vec::new())
        }
    });
    assert!(result.is_err());
    assert_eq!(calls, ["swaymsg", "swaymsg"]);
}
