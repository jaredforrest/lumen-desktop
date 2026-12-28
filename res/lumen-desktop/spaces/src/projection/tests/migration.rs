use super::*;
#[test]
fn locked_observation_defers_all_writes_then_reconciles_fresh_witness() {
    let (root, mut policy, mut node) = fixture();
    policy.assign("wayland:editor", "all", None).unwrap();
    let before = policy.state.clone();
    crate::reconcile_membership_observed(
        &mut policy,
        &tree(&node),
        "session",
        &json!({"lumen_session_lock":{"available":true,"locked":true}}),
        |_| -> Result<()> { panic!("locked observation must issue no commands") },
    )
    .unwrap();
    assert_eq!(policy.state, before);
    node["lumen_all_desktops"]["revision"] = json!("9007199254740994");
    let mut commands = Vec::new();
    crate::reconcile_membership_observed(
        &mut policy,
        &tree(&node),
        "session",
        &json!({"lumen_session_lock":{"available":true,"locked":false}}),
        |op| {
            commands.push(op.to_owned());
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(commands.len(), 1);
    assert!(commands[0].ends_with(" 9007199254740994 on"));
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn modern_x11_suspension_stays_native_and_owned_legacy_claim_migrates_fresh() {
    let (root, mut policy, mut node) = fixture();
    node["app_id"] = Value::Null;
    node["window"] = json!(2097153);
    node["window_properties"] = json!({"class":"editor"});
    node["shell"] = json!("xwayland");
    node["lumen_all_desktops"]["supported"] = json!(false);
    node["lumen_all_desktops"]["reason"] = json!("fullscreen-suspended");
    policy.assign("x11:editor", "all", None).unwrap();
    assert!(uses_native(&node).unwrap());
    reconcile_membership(&mut policy, &tree(&node), "session", |_| -> Result<()> {
        panic!("suspension must not enable sticky")
    })
    .unwrap();
    node["lumen_all_desktops"]["reason"] = json!("native-view-required");
    let legacy_tree = |node: &Value| json!({"nodes":[{"type":"workspace","name":"Origin","floating_nodes":[node]}]});
    let mut requests = Vec::new();
    reconcile_membership(&mut policy, &legacy_tree(&node), "session", |op| {
        requests.push(op.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(requests, ["[con_id=42] sticky enable"]);
    node["sticky"] = json!(true);
    node["lumen_all_desktops"]["reason"] = json!("native-sticky-owned-elsewhere");
    requests.clear();
    reconcile_membership(&mut policy, &legacy_tree(&node), "session", |op| {
        requests.push(op.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(requests, ["[con_id=42] sticky disable"]);
    assert!(policy.state["managed_sticky"]["42"].is_null());
    assert!(policy.state["managed_projection"]["42"].is_null());
    node["sticky"] = json!(false);
    node["lumen_all_desktops"]["supported"] = json!(true);
    node["lumen_all_desktops"]["reason"] = Value::Null;
    requests.clear();
    reconcile_membership(&mut policy, &legacy_tree(&node), "session", |op| {
        requests.push(op.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].starts_with("lumen_projection 42 "));
    assert!(requests[0].ends_with(" on"));
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn stale_enable_and_clear_keep_exact_claim_until_fresh_observation() {
    let (root, mut policy, mut node) = fixture();
    policy.assign("wayland:editor", "all", None).unwrap();
    let mut requests = Vec::new();
    reconcile_membership(&mut policy, &tree(&node), "session", |op| {
        requests.push(op.to_owned());
        Ok(CommandOutcome::Stale)
    })
    .unwrap();
    assert_eq!(requests.len(), 1);
    let claim = policy.state["managed_projection"]["42"].clone();
    assert!(claim.is_object());
    assert_eq!(membership(&node).unwrap().unwrap()["status"], "pending");
    node["lumen_all_desktops"]["enabled"] = json!(true);
    policy.assign("wayland:editor", "none", None).unwrap();
    requests.clear();
    reconcile_membership(&mut policy, &tree(&node), "session", |op| {
        requests.push(op.to_owned());
        Ok(CommandOutcome::Stale)
    })
    .unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].ends_with(" off"));
    assert_eq!(policy.state["managed_projection"]["42"], claim);
    reconcile_membership(&mut policy, &tree(&node), "session", |_| {
        Ok(CommandOutcome::Locked)
    })
    .unwrap();
    assert_eq!(policy.state["managed_projection"]["42"], claim);
    node["lumen_all_desktops"]["enabled"] = json!(false);
    reconcile_membership(
        &mut policy,
        &tree(&node),
        "session",
        |_| -> Result<CommandOutcome> { panic!("confirmed clear must not replay") },
    )
    .unwrap();
    assert!(policy.state["managed_projection"]["42"].is_null());
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
