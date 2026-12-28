use super::*;
#[test]
fn raw_grouping_and_modal_policy_changes_refuse_the_preview() {
    let owners = owners();
    let mut original = native(&owners);
    original.push(legacy(3, owners.0[1].id()));
    let mutations = [
        ("app_id", json!("new.app")),
        ("pid", json!(owners.0[0].id())),
        ("foreign_toplevel_identifier", json!("replacement-id")),
        ("shell", json!("unknown-shell")),
        ("window", json!(1234)),
        (
            "window_properties",
            json!({"class":"Changed","instance":"new","transient_for":1}),
        ),
        (
            "lumen_relationships",
            json!({"version":1,"parent_supported":true,"parent":1,"modal":true}),
        ),
    ];
    for (field, value) in mutations {
        let mut lifecycle = Lifecycle::default();
        lifecycle.refresh(EPOCH, &original);
        let old = snapshot(&lifecycle);
        let mut changed = original.clone();
        changed[2][field] = value;
        lifecycle.refresh(EPOCH, &changed);
        assert!(
            lifecycle
                .require_inventory(&old["inventoryWitness"])
                .is_err(),
            "{field}"
        );
    }
}
#[test]
fn process_advertisement_changes_and_real_exit_are_visible() {
    let mut owners = owners();
    let nodes = native(&owners);
    let mut lifecycle = Lifecycle::default();
    lifecycle.refresh(EPOCH, &nodes);
    let old = snapshot(&lifecycle);
    lifecycle
        .processes
        .get_mut(&owners.0[1].id())
        .unwrap()
        .apps
        .insert("new.advertised.app".into());
    assert!(
        lifecycle
            .require_inventory(&old["inventoryWitness"])
            .is_err()
    );
    let before_exit = snapshot(&lifecycle);
    owners.0[1].kill().unwrap();
    owners.0[1].wait().unwrap();
    lifecycle.prune();
    let after = snapshot(&lifecycle);
    assert_ne!(before_exit["inventoryWitness"], after["inventoryWitness"]);
    assert_eq!(after["captures"].as_array().unwrap().len(), 1);
}
#[test]
fn unsupported_source_is_explicit_in_the_same_snapshot() {
    let owners = owners();
    let mut nodes = native(&owners);
    nodes[0]["focused"] = json!(false);
    let mut other = legacy(3, owners.0[0].id());
    other["focused"] = json!(true);
    nodes.push(other);
    let mut lifecycle = Lifecycle::default();
    lifecycle.refresh(EPOCH, &nodes);
    let observed = snapshot(&lifecycle);
    assert_eq!(observed["source"]["kind"], "unsupported");
    assert_eq!(observed["captures"].as_array().unwrap().len(), 2);
    assert!(!lifecycle.source_focus_matches(&observed["source"]));
}
#[test]
fn worker_restart_and_session_change_cannot_reuse_a_witness() {
    let owners = owners();
    let nodes = native(&owners);
    let mut first = Lifecycle::default();
    first.refresh(EPOCH, &nodes);
    let old = snapshot(&first);
    let mut second = Lifecycle::default();
    second.refresh(EPOCH, &nodes);
    assert!(second.require_inventory(&old["inventoryWitness"]).is_err());
    first.refresh("abcdef0123456789abcdef01", &nodes);
    assert!(first.require_inventory(&old["inventoryWitness"]).is_err());
    first.close();
    assert!(first.native_observation().is_none());
}
#[test]
fn malformed_duplicate_and_oversized_views_disable_observation() {
    let owners = owners();
    let original = native(&owners);
    let mut malformed = original.clone();
    malformed[0]["lumen_relationships"]["modal"] = json!("yes");
    let mut duplicate = original.clone();
    duplicate[1]["foreign_toplevel_identifier"] =
        duplicate[0]["foreign_toplevel_identifier"].clone();
    let mut invalid_text = original.clone();
    invalid_text[1]["app_id"] = json!("x".repeat(257));
    let oversized = (0..=MAX_VIEWS)
        .map(|id| node(id as i64 + 1, owners.0[0].id(), "app.a"))
        .collect::<Vec<_>>();
    for nodes in [malformed, duplicate, invalid_text, oversized] {
        let mut lifecycle = Lifecycle::default();
        lifecycle.refresh(EPOCH, &nodes);
        assert!(lifecycle.native_observation().is_none());
    }
}
#[test]
fn strict_witness_refuses_partial_unknown_or_changed_requests() {
    let owners = owners();
    let nodes = native(&owners);
    let mut lifecycle = Lifecycle::default();
    lifecycle.refresh(EPOCH, &nodes);
    let old = snapshot(&lifecycle)["inventoryWitness"].clone();
    for field in [
        "version", "observer", "epoch", "digest", "count", "revision",
    ] {
        let mut altered = old.clone();
        altered.as_object_mut().unwrap().remove(field);
        assert!(!valid_witness(&altered));
        assert!(lifecycle.require_inventory(&altered).is_err());
    }
    let mut extra = old.clone();
    extra["unknown"] = json!(true);
    assert!(!valid_witness(&extra));
    let mut changed = old;
    changed["digest"] = json!("0".repeat(64));
    assert!(valid_witness(&changed));
    assert!(lifecycle.require_inventory(&changed).is_err());
}
#[test]
fn bounded_view_count_does_not_bypass_aggregate_byte_budget() {
    let owners = owners();
    let text = "x".repeat(256);
    let nodes = (0..MAX_VIEWS)
        .map(|id| {
            let mut value = node(id as i64 + 1, owners.0[0].id(), &text);
            value["foreign_toplevel_identifier"] = json!(format!("{id:04}{}", "z".repeat(252)));
            value["window_properties"] = json!({"class":text,"instance":text,"window_role":text});
            value
        })
        .collect::<Vec<_>>();
    assert_eq!(nodes.len(), MAX_VIEWS);
    let mut lifecycle = Lifecycle::default();
    lifecycle.refresh(EPOCH, &nodes);
    assert!(lifecycle.native_observation().is_none());
}
