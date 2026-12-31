use super::*;
#[test]
fn preferred_connector_is_not_a_fallback_when_output_gains_metadata() {
    let native = json!({"available":true,"separateDisplays":true,"primary":"B","coupled":false});
    let desired = json!({"separateDisplays":true});
    let selected = status(
        &native,
        &desired,
        "B",
        "connector:B",
        "display:[\"Maker\",\"Panel\",\"123\"]",
    )
    .unwrap();
    assert_eq!(selected["fallback"], false);
    let missing = status(
        &native,
        &desired,
        "B",
        "connector:A",
        "display:[\"Maker\",\"Panel\",\"123\"]",
    )
    .unwrap();
    assert_eq!(missing["fallback"], true);
}

#[test]
fn activation_requires_exact_captured_member_and_serializes_decimal_id() {
    let root = std::env::temp_dir().join(format!(
        "lumen-display-activation-test-{}",
        uuid::Uuid::new_v4()
    ));
    let mut policy = Policy::open(root.join("spaces.json")).unwrap();
    policy.state["display_separate"] = json!(false);
    policy.state["display_cohorts"] = json!([{"id":"one","members":{"connector:A":"logical-a"}}]);
    let native = RefCell::new(
        json!({"coupled":true,"available":true,"session":"synthetic","generation":"18446744073709551614"}),
    );
    let mut query = |args: &[&str]| -> Result<Value> {
        if args == ["-t", "get_tree"] {
            Ok(json!({"display_spaces":*native.borrow()}))
        } else {
            Err("unexpected query".into())
        }
    };
    let desktop = json!({"logicalId":"logical-a","outputId":"connector:A","output":"A","name":"first",
            "id":1152921504606846976_i64});
    let command = activation(&policy, &desktop, &mut query).unwrap().unwrap();
    let payload = command
        .strip_prefix("lumen_window display-spaces activate ")
        .unwrap();
    let decoded = (0..payload.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&payload[i..i + 2], 16).unwrap())
        .collect::<Vec<_>>();
    let packet: Value = serde_json::from_slice(&decoded).unwrap();
    assert_eq!(packet["expectedGeneration"], "18446744073709551614");
    assert_eq!(packet["session"], "synthetic");
    assert_eq!(packet["cohort"], "one");
    assert_eq!(packet["workspaceId"], "1152921504606846976");
    native.borrow_mut()["available"] = json!(false);
    assert!(activation(&policy, &desktop, &mut query).is_err());
    native.borrow_mut()["available"] = json!(true);
    let mut wrong = desktop.clone();
    wrong["logicalId"] = json!("other");
    assert!(activation(&policy, &wrong, &mut query).is_err());
    native.borrow_mut()["coupled"] = json!(false);
    assert!(activation(&policy, &desktop, &mut query).unwrap().is_none());
    policy.release();
    let _ = std::fs::remove_dir_all(root);
}
