use super::*;
#[test]
fn only_exact_single_native_witness_refusal_is_stale() {
    assert_eq!(
        checked_reply(Some(0), br#"[{"success":true}]"#).unwrap(),
        CommandOutcome::Applied
    );
    let stale =
        br#"[{"success":false,"parse_error":true,"error":"Projection witness unavailable"}]"#;
    assert_eq!(
        checked_reply(Some(2), stale).unwrap(),
        CommandOutcome::Stale
    );
    for (code, reply) in [
        (Some(0), stale.as_slice()),
        (Some(2), br#"[]"#.as_slice()),
        (
            Some(2),
            br#"[{"success":false,"error":"Projection witness unavailable"}]"#.as_slice(),
        ),
        (
            Some(2),
            br#"[{"success":false,"parse_error":true,"error":"Unknown/invalid command"}]"#
                .as_slice(),
        ),
        (Some(124), br#""#.as_slice()),
    ] {
        assert!(checked_reply(code, reply).is_err());
    }
}
#[test]
fn only_validated_family_pending_admits_the_members_own_direct_intent() {
    let (root, mut policy, mut node) = fixture();
    policy.assign("wayland:editor", "all", None).unwrap();
    node["lumen_all_desktops"]["supported"] = json!(false);
    node["lumen_all_desktops"]["reason"] = json!("owned-family-pending");
    let mut commands = Vec::new();
    reconcile_membership(&mut policy, &tree(&node), "session", |command| {
        commands.push(command.to_string());
        Ok(())
    })
    .unwrap();
    assert_eq!(commands.len(), 1);
    assert!(commands[0].ends_with(" on"));
    assert_eq!(
        policy.state["managed_projection"]["42"],
        identity(&node, "session").unwrap()
    );
    for reason in [
        "relationship-unsupported",
        "owned-family-bounds",
        "owned-family-origin-mismatch",
        "modal-owner-suspended",
        "unknown",
    ] {
        node["lumen_all_desktops"]["reason"] = json!(reason);
        reconcile_membership(&mut policy, &tree(&node), "session", |_| -> Result<()> {
            panic!("unsupported family role must not actuate")
        })
        .unwrap();
    }
    policy.assign("wayland:editor", "none", None).unwrap();
    node["lumen_all_desktops"]["reason"] = json!("owned-family-pending");
    reconcile_membership(&mut policy, &tree(&node), "session", |_| -> Result<()> {
        panic!("an unrelated or unassigned member has no inherited intent")
    })
    .unwrap();
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn grouped_admission_requires_valid_native_role_capability() {
    let (root, policy, mut native) = fixture();
    native["_grouped"] = json!(true);
    assert!(!grouped_assignment_blocked(&native));
    native["lumen_all_desktops"]["supported"] = json!(false);
    native["lumen_all_desktops"]["reason"] = json!("temporarily suspended");
    assert!(!grouped_assignment_blocked(&native));
    native["lumen_all_desktops"]["version"] = json!(99);
    assert!(grouped_assignment_blocked(&native));
    native.as_object_mut().unwrap().remove("lumen_all_desktops");
    assert!(grouped_assignment_blocked(&native));
    native["_grouped"] = json!(false);
    assert!(!grouped_assignment_blocked(&native));
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn tiled_grouped_native_projection_claim_is_exact_and_reversible() {
    let (root, mut policy, mut node) = fixture();
    policy.assign("wayland:editor", "all", None).unwrap();
    let mut calls = Vec::new();
    reconcile_membership(&mut policy, &tree(&node), "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(
        calls,
        [format!(
            "lumen_projection 42 0123456789abcdef0123456789abcdef {} 2 1 9007199254740993 on",
            std::process::id()
        )]
    );
    assert_eq!(
        policy.state["managed_projection"]["42"]["foreign"],
        node["foreign_toplevel_identifier"]
    );
    node["lumen_all_desktops"]["enabled"] = json!(true);
    calls.clear();
    assert_eq!(membership(&node).unwrap().unwrap()["status"], "active");
    reconcile_membership(&mut policy, &tree(&node), "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert!(calls.is_empty());
    policy.assign("wayland:editor", "none", None).unwrap();
    reconcile_membership(&mut policy, &tree(&node), "session", |cmd| {
        calls.push(cmd.to_owned());
        Ok(())
    })
    .unwrap();
    assert!(calls[0].ends_with(" off"));
    drop(policy);
    std::fs::remove_dir_all(root).unwrap();
}
