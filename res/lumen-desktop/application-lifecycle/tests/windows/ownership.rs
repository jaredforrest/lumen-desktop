use super::*;
#[test]
fn native_capture_never_unhides_a_new_process_with_the_same_advertisement() {
    let owners = owners();
    let mut lifecycle = Lifecycle::default();
    let original = nodes(&owners, 13);
    lifecycle.refresh(EPOCH, &original);
    let chosen = capture(&lifecycle, 12);
    let mut expanded = original.clone();
    let mut extra = original[0].clone();
    extra["id"] = json!(20);
    extra["foreign_toplevel_identifier"] = json!("new-owner");
    extra["pid"] = json!(owners.0[1].id());
    extra["focused"] = json!(false);
    extra["lumen_state"]["hidden"] = json!(true);
    expanded.push(extra);
    expanded[1]["lumen_state"]["hidden"] = json!(true);
    lifecycle.refresh(EPOCH, &expanded);
    let plan = lifecycle
        .native_focus_plan(&chosen, &tree(&expanded), true)
        .unwrap();
    let command = plan.command.unwrap();
    assert!(command.contains("[con_id=12] lumen_window unhide"));
    assert!(!command.contains("con_id=20"));
    let mut invalid = chosen.clone();
    invalid["groupInstances"] = json!([]);
    assert!(
        lifecycle
            .native_focus_plan(&invalid, &tree(&expanded), true)
            .is_err()
    );
    let mut unsupported = expanded.clone();
    unsupported[1]
        .as_object_mut()
        .unwrap()
        .remove("foreign_toplevel_identifier");
    lifecycle.refresh(EPOCH, &unsupported);
    assert!(
        !lifecycle
            .window_history
            .captures(&lifecycle)
            .iter()
            .any(|c| c["conId"] == 12)
    );
    assert!(
        lifecycle
            .native_focus_plan(&chosen, &tree(&unsupported), true)
            .is_err()
    );
}
#[test]
fn bounded_native_history_rejects_corruption_and_retired_owner() {
    let mut owners = owners();
    let mut lifecycle = Lifecycle::default();
    let current = nodes(&owners, 13);
    lifecycle.refresh(EPOCH, &current);
    let records = lifecycle.records();
    let valid = lifecycle.window_history.value();
    for field in ["instanceId", "foreignId", "conId", "extra"] {
        let mut invalid = valid.clone();
        invalid[0][field] = match field {
            "conId" => json!(-1),
            "instanceId" => json!("unassociated"),
            _ => json!(""),
        };
        assert!(History::from_saved(&invalid, &records).is_err());
    }
    let mut many = Vec::new();
    for id in 1..=1025 {
        let mut row = valid[0].clone();
        row["conId"] = json!(id);
        row["foreignId"] = json!(format!("surface-{id}"));
        many.push(row);
    }
    assert!(History::from_saved(&json!(many.clone()), &records).is_err());
    let mut bounded = History::default();
    bounded.reconcile(&many);
    assert_eq!(bounded.value().as_array().unwrap().len(), 1024);
    let chosen = capture(&lifecycle, 12);
    owners.0[0].kill().unwrap();
    owners.0[0].wait().unwrap();
    lifecycle.prune();
    assert!(
        lifecycle
            .native_focus_plan(&chosen, &tree(&current), true)
            .is_err()
    );
    assert!(
        !lifecycle
            .window_history
            .captures(&lifecycle)
            .iter()
            .any(|c| c["appId"] == "app")
    );
}

#[test]
fn unsupported_source_is_distinct_from_no_client_and_owned_native_panel_is_exact() {
    let owners = owners();
    let mut lifecycle = Lifecycle::default();
    let supported = nodes(&owners, 13);
    lifecycle.refresh(EPOCH, &supported);
    let native = lifecycle.current_source_focus.clone();
    assert_eq!(native["kind"], "native");
    assert!(lifecycle.source_focus_matches(&native));
    let mut unsupported_a = supported.clone();
    unsupported_a[2]["shell"] = json!("xwayland");
    unsupported_a[2]["window"] = json!(50);
    lifecycle.refresh(EPOCH, &unsupported_a);
    let unknown = lifecycle.current_source_focus.clone();
    assert_eq!(unknown["kind"], "unsupported");
    assert!(!lifecycle.source_focus_matches(&unknown));
    assert!(!lifecycle.source_focus_matches(&Value::Null));
    let mut unsupported_b = unsupported_a.clone();
    unsupported_b[2]["id"] = json!(99);
    lifecycle.refresh(EPOCH, &unsupported_b);
    assert!(!lifecycle.source_focus_matches(&unknown));
    assert!(!lifecycle.source_focus_matches(&Value::Null));
    let mut unregistered = supported.clone();
    unregistered[2]["app_id"] = Value::Null;
    let flattened = lumen_application_lifecycle::window_nodes(&tree(&unregistered)).unwrap();
    assert_eq!(flattened.len(), 3);
    lifecycle.refresh(EPOCH, &flattened);
    assert_eq!(lifecycle.current_source_focus["kind"], "unsupported");
    assert!(!lifecycle.source_focus_matches(&Value::Null));
    let mut none = supported.clone();
    for node in &mut none {
        node["focused"] = json!(false);
    }
    lifecycle.refresh(EPOCH, &none);
    let empty = lifecycle.current_source_focus.clone();
    assert_eq!(empty["kind"], "none");
    assert!(lifecycle.source_focus_matches(&empty));
    assert!(!lifecycle.source_focus_matches(&Value::Null));
    let mut owned = supported.clone();
    owned[2]["app_id"] = json!("org.quickshell");
    lifecycle.refresh(EPOCH, &owned);
    let panel = lifecycle.current_source_focus.clone();
    assert_eq!(panel["kind"], "native");
    assert_eq!(panel["appId"], "org.quickshell");
    assert!(lifecycle.source_focus_matches(&panel));
    assert!(lifecycle.native_record(&owned[2]).is_none());
    owned[2]["foreign_toplevel_identifier"] = json!("different-owned-panel");
    lifecycle.refresh(EPOCH, &owned);
    assert!(!lifecycle.source_focus_matches(&panel));
}
