use super::*;
use serde_json::json;
fn node(id: i64, workspace: &str, focused: bool) -> Value {
    json!({"id":id,"type":"con","pid":10,"app_id":"app","shell":"xdg_shell","window":null,"name":"identical",
            "focused":focused,"lumen_state":{"version":1,"hidden":false,"minimised":false,
                "restore_workspace":workspace},"lumen_relationships":{"version":1,"parent_supported":true,"parent":null,
                "modal":null}})
}
fn tree(nodes: Vec<Value>) -> Value {
    json!({"type":"root","nodes":[{"type":"workspace","name":"one","nodes":nodes}]})
}
#[test]
fn projected_picker_scope_does_not_replace_origin_restore() {
    let mut focused = node(1, "origin", true);
    focused["app_id"] = json!("other");
    focused["lumen_all_desktops"] = json!({"version":1,"enabled":true,"supported":true,"reason":null,"revision":"3",
            "projected":true,"origin_workspace":{"id":"1","name":"origin"},"origin_output":{"id":"4","name":"display"},
            "effective_workspace":{"id":"2","name":"one"},"effective_output":{"id":"4","name":"display"}});
    let mut selected = node(2, "one", false);
    selected["lumen_state"]["minimised"] = json!(true);
    let t = tree(vec![focused.clone(), selected]);
    assert!(native_focus_plan(&t, 2, &[], false).unwrap().focus_allowed);
    assert_eq!(
        app_focus_command(&t, "app", &["identical".into()], false).unwrap(),
        Some("[con_id=2] scratchpad show, focus".into())
    );
    focused["lumen_all_desktops"]["version"] = json!(2);
    assert!(native_focus_plan(&tree(vec![focused, node(2, "one", false)]), 2, &[], false).is_err());
}
#[test]
fn global_activation_preserves_well_formed_suspended_source_and_target() {
    let unsupported = json!({"version":1,"enabled":true,"supported":false,"reason":"suspended","revision":"9",
            "projected":false,"origin_workspace":null,"origin_output":null,"effective_workspace":null,
            "effective_output":null});
    let mut focused = node(1, "one", true);
    focused["app_id"] = json!("other");
    focused["lumen_all_desktops"] = unsupported.clone();
    let mut target = node(2, "two", false);
    target["lumen_all_desktops"] = unsupported;
    target["lumen_state"]["minimised"] = json!(true);
    let t = tree(vec![focused.clone(), target.clone()]);
    assert_eq!(
        native_focus_plan(&t, 2, &[], true)
            .unwrap()
            .command
            .as_deref(),
        Some("[con_id=2] scratchpad show, focus")
    );
    assert_eq!(
        app_focus_command(&t, "app", &["identical".into()], true)
            .unwrap()
            .as_deref(),
        Some("[con_id=2] scratchpad show, focus")
    );
    assert!(native_focus_plan(&t, 2, &[], false).is_err());
    assert!(app_focus_command(&t, "app", &["identical".into()], false).is_err());
    target["lumen_all_desktops"]["version"] = json!(2);
    let malformed = tree(vec![focused, target]);
    assert!(native_focus_plan(&malformed, 2, &[], true).is_err());
    assert!(app_focus_command(&malformed, "app", &["identical".into()], true).is_err());
}
#[test]
fn exact_native_id_ignores_duplicate_titles_and_refuses_closed_target() {
    let t = tree(vec![node(1, "one", true), node(2, "one", false)]);
    let p = native_focus_plan(&t, 2, &[1, 2], true).unwrap();
    assert_eq!(p.command.as_deref(), Some("[con_id=2] focus"));
    assert_eq!(p.target["id"], 2);
    assert!(native_focus_plan(&t, 3, &[1, 2], true).is_err());
}
#[test]
fn native_hidden_minimized_restore_and_workspace_policy() {
    let mut selected = node(2, "two", false);
    selected["lumen_state"]["hidden"] = json!(true);
    let t = tree(vec![node(1, "one", true), selected]);
    let p = native_focus_plan(&t, 2, &[2], false).unwrap();
    assert!(!p.focus_allowed);
    assert_eq!(p.command.as_deref(), Some("[con_id=2] lumen_window unhide"));
    let mut selected = node(2, "one", false);
    selected["lumen_state"]["minimised"] = json!(true);
    let p = native_focus_plan(&tree(vec![node(1, "one", true), selected]), 2, &[2], true).unwrap();
    assert_eq!(
        p.command.as_deref(),
        Some("[con_id=2] scratchpad show, focus")
    );
}
#[test]
fn native_modal_redirect_and_ambiguous_graph_share_existing_policy() {
    let mut child = node(3, "one", false);
    child["lumen_relationships"]["parent"] = json!(2);
    child["lumen_relationships"]["modal"] = json!(true);
    let t = tree(vec![
        node(1, "one", true),
        node(2, "one", false),
        child.clone(),
    ]);
    let p = native_focus_plan(&t, 2, &[2], true).unwrap();
    assert_eq!(p.target["id"], 3);
    assert_eq!(p.command.as_deref(), Some("[con_id=3] focus"));
    child["id"] = json!(4);
    let mut all = t["nodes"][0]["nodes"].as_array().unwrap().clone();
    all.push(child);
    assert!(native_focus_plan(&tree(all), 2, &[2], true).is_err());
}
