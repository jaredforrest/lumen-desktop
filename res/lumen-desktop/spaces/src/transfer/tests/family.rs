use super::*;
#[test]
fn managed_x11_transfer_uses_observed_owner_and_bounded_window_identity() {
    let mut tree = ordinary_family_tree();
    let members = tree["nodes"][0]["nodes"][0]["nodes"]
        .as_array_mut()
        .unwrap();
    for (index, member) in members.iter_mut().enumerate() {
        member["shell"] = json!("xwayland");
        member["window"] = json!(100 + index);
        member["lumen_relationships"]["modal"] = json!(false);
    }
    assert_eq!(source_family(&tree, &json!(8)).unwrap().1.len(), 2);
    for invalid in [Value::Null, json!(0), json!(4294967296_u64)] {
        let mut rejected = tree.clone();
        rejected["nodes"][0]["nodes"][0]["nodes"][0]["window"] = invalid;
        assert!(source(&rejected, &json!(8)).is_err());
    }
    tree["nodes"][0]["nodes"][0]["nodes"][1]["lumen_relationships"]["parent_supported"] =
        json!(false);
    assert!(source(&tree, &json!(8)).is_err());
}
#[test]
fn native_family_refusal_is_observed_even_when_unsupported_parent_is_redacted() {
    let mut tree = ordinary_family_tree();
    tree["nodes"][0]["nodes"][0]["nodes"][0]["shell"] = json!("xwayland");
    tree["nodes"][0]["nodes"][0]["nodes"][0]["window"] = json!(100);
    tree["nodes"][0]["nodes"][0]["nodes"][1]["shell"] = json!("xwayland");
    tree["nodes"][0]["nodes"][0]["nodes"][1]["window"] = json!(101);
    tree["nodes"][0]["nodes"][0]["nodes"][1]["window_properties"]["transient_for"] = json!(100);
    tree["nodes"][0]["nodes"][0]["nodes"][1]["lumen_relationships"]["parent"] = Value::Null;
    tree["nodes"][0]["nodes"][0]["nodes"][1]["lumen_relationships"]["parent_supported"] =
        json!(false);
    assert!(source(&tree, &json!(8)).is_err());
    tree["nodes"][0]["nodes"][0]["nodes"][1]["window_properties"]["transient_for"] = json!(999);
    assert!(source(&tree, &json!(8)).is_ok());
    tree["nodes"][0]["nodes"][0]["nodes"][1]["window_properties"]["transient_for"] = json!(100);
    tree["nodes"][0]["nodes"][0]["nodes"][1]["shell"] = json!("xdg_shell");
    assert!(source(&tree, &json!(8)).is_ok());
}
#[test]
fn enabled_projection_retains_every_family_member_until_explicitly_cleared() {
    let metadata = json!({"version":1,"enabled":true,"supported":false,"projected":false,
            "reason":"relationship-unsupported","revision":"7","origin_workspace":{"id":"4","name":"one"},
            "effective_workspace":{"id":"4","name":"one"},"origin_output":{"id":"2","name":"HEADLESS-1"},
            "effective_output":{"id":"2","name":"HEADLESS-1"}});
    for member in [0, 1] {
        let mut tree = ordinary_family_tree();
        tree["nodes"][0]["nodes"][0]["nodes"][member]["lumen_all_desktops"] = metadata.clone();
        assert!(source(&tree, &json!(8)).is_err());
        tree["nodes"][0]["nodes"][0]["nodes"][member]["lumen_all_desktops"]["enabled"] =
            json!(false);
        assert!(source(&tree, &json!(8)).is_ok());
        tree["nodes"][0]["nodes"][0]["nodes"][member]["lumen_all_desktops"]["version"] = json!(2);
        assert!(source(&tree, &json!(8)).is_err());
    }
}
#[test]
fn tiled_root_accepts_only_floating_ordinary_descendants() {
    let mut family = ordinary_family_tree();
    family["nodes"][0]["nodes"][0]["nodes"][0]["floating"] = json!("user_off");
    assert!(source(&family, &json!(8)).is_ok());
    family["nodes"][0]["nodes"][0]["nodes"][1]["floating"] = json!("user_off");
    assert!(source(&family, &json!(8)).is_err());
}
#[test]
fn ordinary_nonmodal_floating_family_is_captured_with_child_geometry() {
    let mut family = ordinary_family_tree();
    assert!(source(&family, &json!(8)).is_ok());
    assert!(source(&family, &json!(9)).is_err());
    let before = snapshot(&family).unwrap();
    family["nodes"][0]["nodes"][0]["nodes"][1]["rect"]["x"] = json!(22);
    assert_ne!(before, snapshot(&family).unwrap());
    family["nodes"][0]["nodes"][0]["nodes"][1]["lumen_relationships"]["modal"] = json!(true);
    assert!(source(&family, &json!(8)).is_err());
    family["nodes"][0]["nodes"][0]["nodes"][1]["lumen_relationships"]["modal"] = json!("unknown");
    assert!(source(&family, &json!(8)).is_err());
    family["nodes"][0]["nodes"][0]["nodes"][1]["lumen_relationships"]["modal"] = json!(false);
    let child = family["nodes"][0]["nodes"][0]["nodes"][1].clone();
    for index in 0..14 {
        let mut extra = child.clone();
        extra["id"] = json!(10 + index);
        extra["foreign_toplevel_identifier"] = json!(format!("child-{index}"));
        family["nodes"][0]["nodes"][0]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(extra);
    }
    assert!(source(&family, &json!(8)).is_ok());
    let mut extra = child;
    extra["id"] = json!(24);
    family["nodes"][0]["nodes"][0]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(extra);
    assert!(source(&family, &json!(8)).is_err());
}
#[test]
fn visible_grouped_root_is_not_a_blanket_transfer_exclusion() {
    let mut grouped = tree();
    let state = &mut grouped["nodes"][0]["nodes"][0]["nodes"][0]["lumen_state"];
    state["group_member"] = json!(true);
    state["group_hidden"] = json!(false);
    assert!(source(&grouped, &json!(8)).is_ok());
    grouped["nodes"][0]["nodes"][0]["nodes"][0]["lumen_state"]["group_hidden"] = json!(true);
    assert!(source(&grouped, &json!(8)).is_err());
}
#[test]
fn actual_native_null_dialog_is_independent_but_owned_or_masked_source_refuses() {
    let base = tree();
    assert!(snapshot(&base).is_ok());
    assert!(source(&base, &json!(8)).is_ok());
    let mut owned = base.clone();
    owned["nodes"][0]["nodes"][0]["nodes"][0]["app_id"] = json!("org.quickshell");
    assert!(source(&owned, &json!(8)).is_ok());
    for (section, key, value) in [
        ("lumen_relationships", "modal", json!(true)),
        ("lumen_relationships", "parent_supported", json!(false)),
        ("lumen_relationships", "parent", json!(7)),
        ("lumen_state", "group_hidden", json!(true)),
        ("lumen_state", "pair_owned", json!(true)),
        ("lumen_state", "hidden", json!(true)),
        ("lumen_state", "minimised", json!(true)),
        ("lumen_state", "filled", json!(true)),
        ("lumen_state", "desktop_hidden", json!(true)),
    ] {
        let mut changed = base.clone();
        changed["nodes"][0]["nodes"][0]["nodes"][0][section][key] = value;
        assert!(source(&changed, &json!(8)).is_err(), "{section}.{key}");
    }
    let mut changed = base.clone();
    changed["nodes"][0]["nodes"][0]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":9,"lumen_relationships":{"parent":8}}));
    assert!(source(&changed, &json!(8)).is_err());
}
