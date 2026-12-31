use super::*;
use crate::reconcile_membership;
fn fixture() -> (std::path::PathBuf, Policy, Value) {
    let root = std::env::temp_dir().join(format!("lumen-projection-test-{}", uuid::Uuid::new_v4()));
    let policy = Policy::open(root.join("spaces.json")).unwrap();
    let node = json!({"id":42,"pid":std::process::id(),"app_id":"editor","shell":"xdg_shell","sticky":false,
            "foreign_toplevel_identifier":"0123456789abcdef0123456789abcdef",
            "lumen_relationships":{"parent_supported":true,"parent":null,"modal":null},
            "lumen_all_desktops":{"version":1,"enabled":false,"supported":true,"reason":null,
                "revision":"9007199254740993","projected":false,
                "origin_workspace":{"id":"2","name":"Origin"},"origin_output":{"id":"1","name":"HEADLESS-1"},
                "effective_workspace":{"id":"2","name":"Origin"},"effective_output":{"id":"1","name":"HEADLESS-1"}}});
    (root, policy, node)
}
fn tree(node: &Value) -> Value {
    json!({"nodes":[{"type":"workspace","name":"Origin","nodes":[node]}]})
}
#[test]
fn missing_xres_identity_does_not_select_an_older_provider_sticky_route() {
    let (root, mut policy, mut node) = fixture();
    node["shell"] = json!("xwayland");
    node["window"] = json!(99);
    node["window_properties"] = json!({"class":"editor"});
    node["lumen_all_desktops"]["supported"] = json!(false);
    node["lumen_all_desktops"]["reason"] = json!("native-view-required");
    assert!(!uses_native(&node).unwrap());
    node["pid"] = json!(0);
    assert!(uses_native(&node).unwrap());
    policy.assign("x11:editor", "all", None).unwrap();
    reconcile_membership(&mut policy, &tree(&node), "session", |_| -> Result<()> {
        panic!("Missing verified XRes identity cannot actuate any backend")
    })
    .unwrap();
    assert!(
        policy.state["managed_projection"]
            .as_object()
            .is_none_or(|records| records.is_empty())
    );
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn unsupported_xwayland_metadata_preserves_legacy_sticky_status_and_ownership() {
    let (root, mut policy, mut node) = fixture();
    node["app_id"] = Value::Null;
    node["window"] = json!(2097153);
    node["window_properties"] = json!({"class":"editor"});
    node["shell"] = json!("xwayland");
    node["lumen_all_desktops"]["supported"] = json!(false);
    node["lumen_all_desktops"]["reason"] = json!("native-view-required");
    policy.assign("x11:editor", "all", None).unwrap();
    let make_tree = |node: &Value| json!({"nodes":[{"type":"workspace","name":"Origin","floating_nodes":[node]}]});
    let mut calls = Vec::new();
    reconcile_membership(&mut policy, &make_tree(&node), "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, ["[con_id=42] sticky enable"]);
    assert!(policy.state["managed_projection"].is_null());
    node["sticky"] = json!(true);
    let observed = crate::windows(&make_tree(&node));
    assert_eq!(
        crate::membership(&policy, &observed[0], "session")["status"],
        "active"
    );
    calls.clear();
    policy.assign("x11:editor", "none", None).unwrap();
    reconcile_membership(&mut policy, &make_tree(&node), "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, ["[con_id=42] sticky disable"]);
    policy.assign("x11:editor", "all", None).unwrap();
    calls.clear();
    reconcile_membership(&mut policy, &make_tree(&node), "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    policy.assign("x11:editor", "none", None).unwrap();
    reconcile_membership(&mut policy, &make_tree(&node), "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert!(calls.is_empty());
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
mod family;
mod migration;
mod ownership;
