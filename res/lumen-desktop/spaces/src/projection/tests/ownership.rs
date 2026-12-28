use super::*;
#[test]
fn unowned_sticky_and_replaced_process_or_foreign_identity_are_untouched() {
    let (root, mut policy, mut node) = fixture();
    policy.assign("wayland:editor", "all", None).unwrap();
    node["sticky"] = json!(true);
    node["lumen_all_desktops"]["supported"] = json!(false);
    node["lumen_all_desktops"]["reason"] = json!("native-sticky-owned-elsewhere");
    reconcile_membership(&mut policy, &tree(&node), "session", |_| -> Result<()> {
        panic!("unowned sticky changed")
    })
    .unwrap();
    node["sticky"] = json!(false);
    node["lumen_all_desktops"]["supported"] = json!(true);
    node["lumen_all_desktops"]["reason"] = Value::Null;
    reconcile_membership(&mut policy, &tree(&node), "session", |_| Ok(())).unwrap();
    node["lumen_all_desktops"]["enabled"] = json!(true);
    node["foreign_toplevel_identifier"] = json!("ffffffffffffffffffffffffffffffff");
    policy.assign("wayland:editor", "none", None).unwrap();
    reconcile_membership(&mut policy, &tree(&node), "session", |_| -> Result<()> {
        panic!("replacement changed")
    })
    .unwrap();
    assert!(
        policy.state["managed_projection"]
            .as_object()
            .unwrap()
            .is_empty()
    );
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn owned_legacy_sticky_migration_precedes_projection_and_suspended_clear_waits() {
    let (root, mut policy, mut node) = fixture();
    policy.assign("wayland:editor", "all", None).unwrap();
    policy.state["managed_sticky"]["42"] = process_instance(&node, "session").unwrap();
    node["sticky"] = json!(true);
    node["lumen_all_desktops"]["supported"] = json!(false);
    node["lumen_all_desktops"]["reason"] = json!("native-sticky-owned-elsewhere");
    let mut calls = Vec::new();
    reconcile_membership(&mut policy, &tree(&node), "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, ["[con_id=42] sticky disable"]);
    node["sticky"] = json!(false);
    node["lumen_all_desktops"]["supported"] = json!(true);
    node["lumen_all_desktops"]["reason"] = Value::Null;
    reconcile_membership(&mut policy, &tree(&node), "session", |_| Ok(())).unwrap();
    node["lumen_all_desktops"]["enabled"] = json!(true);
    node["lumen_all_desktops"]["supported"] = json!(false);
    node["lumen_all_desktops"]["reason"] = json!("origin-unavailable");
    for key in [
        "origin_workspace",
        "origin_output",
        "effective_workspace",
        "effective_output",
    ] {
        node["lumen_all_desktops"][key] = Value::Null;
    }
    policy.assign("wayland:editor", "none", None).unwrap();
    reconcile_membership(&mut policy, &tree(&node), "session", |_| -> Result<()> {
        panic!("hidden origin fabricated")
    })
    .unwrap();
    assert!(policy.state["managed_projection"]["42"].is_object());
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
