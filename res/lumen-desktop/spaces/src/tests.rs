use super::*;
fn fixture() -> (PathBuf, Policy, Vec<Value>, Vec<Value>) {
    let root = std::env::temp_dir().join(format!("lumen-spaces-test-{}", new_id()));
    let mut policy = Policy::open(root.join("spaces.json")).unwrap();
    let outputs =
        vec![json!({"name":"A","make":"Acme","model":"Panel","serial":"123","active":true})];
    let workspaces = (1..=3)
        .map(|id| json!({"id":id,"name":id.to_string(),"output":"A","visible":id==1}))
        .collect::<Vec<_>>();
    policy.reconcile(&workspaces, &outputs).unwrap();
    (root, policy, workspaces, outputs)
}
#[test]
fn identity_order_and_typed_assignment_survive_restart() {
    let (root, mut policy, mut workspaces, outputs) = fixture();
    let key = policy.current[&1].clone();
    workspaces[0]["name"] = json!("Work");
    policy.reconcile(&workspaces, &outputs).unwrap();
    assert_eq!(policy.current[&1], key);
    let initial = policy.current.clone();
    policy.focus(2).unwrap();
    policy.focus(3).unwrap();
    assert_eq!(
        policy.order(None),
        vec![
            initial[&3].clone(),
            initial[&2].clone(),
            initial[&1].clone()
        ]
    );
    policy.configure(false).unwrap();
    assert_eq!(
        policy.order(None),
        vec![
            initial[&1].clone(),
            initial[&2].clone(),
            initial[&3].clone()
        ]
    );
    policy
        .assign("wayland:editor", "desktop", Some(&initial[&2]))
        .unwrap();
    assert_eq!(
        policy.destination(&json!({"app_id":"editor"}))["workspace"],
        "2"
    );
    assert_eq!(
        policy.destination(&json!({"window_properties":{"class":"editor"}}))["status"],
        "unassigned"
    );
    policy.release();
    let mut restarted = Policy::open(root.join("spaces.json")).unwrap();
    workspaces[0]["id"] = json!(90);
    restarted.reconcile(&workspaces, &outputs).unwrap();
    assert_eq!(restarted.current[&90], key);
    assert_eq!(
        restarted.destination(&json!({"app_id":"editor"}))["workspace"],
        "2"
    );
    drop(restarted);
    drop(policy);
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn unavailable_assignment_and_revision_fail_closed() {
    let (root, mut policy, workspaces, outputs) = fixture();
    policy
        .assign("wayland:editor", "desktop", Some("missing"))
        .unwrap();
    assert_eq!(
        policy.destination(&json!({"app_id":"editor"}))["status"],
        "unavailable"
    );
    policy.assign("wayland:editor", "all", None).unwrap();
    assert_eq!(
        policy.destination(&json!({"app_id":"editor"}))["scope"],
        "current-display"
    );
    assert!(
        policy
            .assign("wayland:editor", "all", Some("target"))
            .is_err()
    );
    let revision = policy.state["revision"].as_i64().unwrap();
    assert!(policy.create("connector:missing", revision).is_err());
    assert!(policy.create("connector:missing", revision - 1).is_err());
    let output = Policy::display(&outputs[0]).unwrap();
    policy
        .assign("wayland:editor", "display", Some(&output))
        .unwrap();
    assert_eq!(
        policy.destination(&json!({"app_id":"editor"}))["workspace"],
        "1"
    );
    policy.reconcile(&[], &[]).unwrap();
    assert_eq!(
        policy.destination(&json!({"app_id":"editor"}))["fallback"],
        "keep-current-placement"
    );
    policy.reconcile(&workspaces, &outputs).unwrap();
    assert_eq!(
        policy.destination(&json!({"app_id":"editor"}))["workspace"],
        "1"
    );
    drop(policy);
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn membership_changes_only_owned_sticky_windows() {
    let (root, mut policy, _, _) = fixture();
    policy.assign("wayland:editor", "all", None).unwrap();
    let node = json!({"id":42,"pid":std::process::id(),"app_id":"editor","sticky":false,
            "lumen_relationships":{"parent_supported":true,"parent":null,"modal":null}});
    let tree = json!({"nodes":[{"type":"workspace","name":"1","floating_nodes":[node]}]});
    let mut calls = Vec::new();
    reconcile_membership(&mut policy, &tree, "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, ["[con_id=42] sticky enable"]);
    let mut sticky = tree.clone();
    sticky["nodes"][0]["floating_nodes"][0]["sticky"] = json!(true);
    calls.clear();
    reconcile_membership(&mut policy, &sticky, "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert!(calls.is_empty());
    policy.assign("wayland:editor", "none", None).unwrap();
    reconcile_membership(&mut policy, &sticky, "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, ["[con_id=42] sticky disable"]);
    policy.assign("wayland:editor", "all", None).unwrap();
    calls.clear();
    reconcile_membership(&mut policy, &sticky, "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    policy.assign("wayland:editor", "none", None).unwrap();
    reconcile_membership(&mut policy, &sticky, "replacement", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert!(calls.is_empty());
    drop(policy);
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn unsupported_membership_and_grouped_windows_remain_untouched() {
    let (root, policy, _, _) = fixture();
    for change in [
        json!({"_floating":false}),
        json!({"_grouped":true}),
        json!({"fullscreen_mode":1}),
        json!({"lumen_pair":{"id":4}}),
        json!({"lumen_relationships":{"parent_supported":false}}),
        json!({"lumen_relationships":{"parent_supported":true,"parent":9}}),
        json!({"lumen_relationships":{"parent_supported":true,"modal":true}}),
        json!({"lumen_state":{"filled":true}}),
    ] {
        let mut node = json!({"_floating":true,"_grouped":false,"lumen_relationships":{"parent_supported":true,
                    "parent":null,"modal":null}});
        for (key, value) in change.as_object().unwrap() {
            node[key] = value.clone();
        }
        assert!(membership_reason(&node).is_some(), "{node}");
    }
    let tree = json!({"window_groups":{"groups":[{"members":[{"id":42}]}]},
            "nodes":[{"type":"workspace","name":"1","floating_nodes":[{"id":42,"pid":12,"app_id":"editor"}]}]});
    let node = &windows(&tree)[0];
    assert_eq!(node["_floating"], true);
    assert_eq!(node["_grouped"], true);
    assert_eq!(node["_workspace"], "1");
    drop(policy);
    fs::remove_dir_all(root).unwrap();
}
