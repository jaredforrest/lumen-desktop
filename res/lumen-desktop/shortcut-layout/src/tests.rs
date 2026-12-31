use super::*;
fn binding(symbol: &str, mods: u8) -> Value {
    json!({"kind":"symbol","keys":[xkb::symbol(symbol)],"mode":"default","device":"*","modifiers":mods,"group":null,
            "release":false,"locked":false,"inhibited":false,"noRepeat":false})
}
fn seat(layout: &str, records: Vec<Value>, mode: &str) -> Value {
    json!([{"name":"seat0","lumen_shortcut_layout":{"version":1,"available":true,"layout":0,"name":layout,
                "keymap":xkb::tests::keymap(layout),"modifierIndexes":[0,1,2,3,4,5,6,7],
                "bindings":{"version":1,"bounded":true,"activeMode":mode,"records":records}}}])
}
fn registry() -> Value {
    json!({"version":1,"valid":true,"bindings":[{"id":"test.plus","action":"test.plus","enabled":true,"mode":"default",
                "physical":{"key":"plus","modifiers":["Control"],"device":"*","trigger":"press"}}]})
}
#[test]
fn output_budget_rejects_before_retaining_additional_rows() {
    let row = json!({"keys":["one","two"],"name":"bounded"});
    let mut remaining = serde_json::to_vec(&row).unwrap().len();
    charge(&row, &mut remaining).unwrap();
    assert_eq!(remaining, 0);
    assert!(charge(&row, &mut remaining).is_err());
}
#[test]
fn actual_native_symbol_code_custom_and_mode_inventory_recalculates_shared_labels() {
    let mut observer = Observer::default();
    let registry = registry();
    let bindings = vec![binding("plus", 4), binding("equal", 5)];
    let us = observer
        .observe(
            &seat("us", bindings.clone(), "default"),
            &registry,
            "session-a",
        )
        .unwrap();
    assert_eq!(us["seats"][0]["declared"][0]["collision"], true);
    assert_eq!(us["seats"][0]["declared"][0]["hintAvailable"], false);
    let de = observer
        .observe(
            &seat("de", bindings.clone(), "default"),
            &registry,
            "session-a",
        )
        .unwrap();
    assert_eq!(de["seats"][0]["declared"][0]["collision"], false);
    assert_eq!(de["seats"][0]["declared"][0]["hintAvailable"], true);
    assert_ne!(us["generation"], de["generation"]);
    assert_ne!(
        us["seats"][0]["declared"][0]["keycaps"],
        de["seats"][0]["declared"][0]["keycaps"]
    );
    let repeat = observer
        .observe(
            &seat("de", bindings.clone(), "default"),
            &registry,
            "session-a",
        )
        .unwrap();
    assert_eq!(de, repeat);
    let changed_mode = observer
        .observe(&seat("de", bindings, "resize"), &registry, "session-a")
        .unwrap();
    assert_ne!(de["generation"], changed_mode["generation"]);
    assert_eq!(
        changed_mode["seats"][0]["declared"][0]["hintAvailable"],
        false
    );
    assert_eq!(changed_mode["commandIdentityVerified"], false);

    check_keycode(&mut observer, &registry);
    let new_session = observer
        .observe(
            &seat("de", vec![binding("plus", 4)], "default"),
            &registry,
            "session-b",
        )
        .unwrap();
    assert_ne!(de["generation"], new_session["generation"]);
}

fn check_keycode(observer: &mut Observer, registry: &Value) {
    let mut code = binding("equal", 5);
    code["kind"] = json!("code");
    code["keys"] = json!([21]);
    let code = observer
        .observe(
            &seat("us", vec![binding("plus", 4), code], "default"),
            registry,
            "session-a",
        )
        .unwrap();
    assert_eq!(code["seats"][0]["native"][0]["conflicts"], json!([1]));
    assert_eq!(
        code["seats"][0]["native"][1]["label"],
        "Custom shortcut / command identity unverified"
    );
}
#[test]
fn candidate_preflight_checks_real_layout_and_never_excludes_unverified_old_commands() {
    let registry = registry();
    let actual = vec![binding("equal", 5)];
    let us = seat("us", actual.clone(), "default");
    assert!(
        preflight(&us, &registry, "test.plus", "session")
            .unwrap_err()
            .contains("physically overlaps")
    );
    let de = seat("de", actual, "default");
    assert_eq!(
        preflight(&de, &registry, "test.plus", "session").unwrap()["valid"],
        true
    );
    let old = seat("de", vec![binding("plus", 4)], "default");
    assert!(
        preflight(&old, &registry, "test.plus", "session")
            .unwrap_err()
            .contains("not excluded")
    );
    let mode = seat("de", vec![], "resize");
    assert!(preflight(&mode, &registry, "test.plus", "session").is_err());
    assert!(preflight(&json!([]), &registry, "test.plus", "session").is_err());
    assert!(preflight(&json!([3]), &registry, "test.plus", "session").is_err());
}
#[test]
fn absence_bounds_incomplete_sequences_and_device_scope_are_truthful() {
    let mut observer = Observer::default();
    let registry = registry();
    let empty = observer
        .observe(&seat("us", vec![], "default"), &registry, "session")
        .unwrap();
    assert_eq!(empty["seats"][0]["declared"][0]["present"], false);
    assert_eq!(empty["seats"][0]["declared"][0]["hintAvailable"], false);
    let mut value = seat("us", vec![binding("plus", 4)], "default");
    value[0]["lumen_shortcut_layout"]["bindings"]["bounded"] = json!(false);
    assert!(observer.observe(&value, &registry, "session").is_err());
    value[0]["lumen_shortcut_layout"]["bindings"]["bounded"] = json!(true);
    value[0]["lumen_shortcut_layout"]["bindings"]["records"][0]["keys"] =
        json!([1, 2, 3, 4, 5, 6, 7, 8, 9]);
    assert!(observer.observe(&value, &registry, "session").is_err());
    let mut multi = binding("plus", 4);
    multi["keys"] = json!([1, 2]);
    multi["device"] = json!("specific keyboard");
    let value = observer
        .observe(&seat("us", vec![multi], "default"), &registry, "session")
        .unwrap();
    let diagnostics = value["diagnostics"].to_string();
    assert!(diagnostics.contains("Multi-key"));
    assert!(diagnostics.contains("Device-specific"));
    assert_eq!(value["seats"][0]["native"][0]["reachable"], false);
}
