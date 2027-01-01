use super::*;

fn configured() -> Snapshot {
    Snapshot {
        catalog: json!({"editable":true,"bindings":[{"id":"test","editable":true}]}),
        registry: json!({"bindings":[{"id":"sway:Mod4+a","enabled":true,"action":"test"}]}),
        generation: "current".into(),
        runtime: Some(json!({})),
        runtime_error: String::new(),
    }
}
#[test]
fn stale_protected_and_unconfirmed_edits_are_refused() {
    let mut snapshot = configured();
    let request = json!({"id":"test","generation":"current"});
    assert!(editable(&request, &snapshot).is_ok());
    snapshot.generation = "new".into();
    assert!(editable(&request, &snapshot).is_err());
    snapshot.generation = "current".into();
    snapshot.catalog["bindings"][0]["editable"] = json!(false);
    assert!(editable(&request, &snapshot).is_err());
    snapshot.catalog["bindings"][0]["editable"] = json!(true);
    snapshot.runtime = None;
    assert!(editable(&request, &snapshot).is_err());
}
#[test]
fn confirmation_requires_the_declared_action_and_the_effective_registry_to_agree() {
    let mut snapshot = configured();
    let enabled = json!({"enabled":true,"chord":"Mod4+a","action":"test"});
    let disabled = json!({"enabled":false,"chord":null,"defaultChord":"Mod4+a","action":"test"});
    assert!(effective(&snapshot, &enabled, Some("Mod4+a")));
    assert!(!effective(&snapshot, &disabled, None));
    snapshot.registry["bindings"][0]["action"] = json!("other");
    assert!(!effective(&snapshot, &enabled, Some("Mod4+a")));
    snapshot.registry["bindings"] = json!([]);
    assert!(effective(&snapshot, &disabled, None));
    snapshot.registry["bindings"] = Value::Null;
    assert!(!effective(&snapshot, &disabled, None));
    assert!(!effective(&snapshot, &enabled, Some("Mod4+a")));
}
#[test]
fn chord_validation_preserves_the_allowed_edit_modes() {
    let row = json!({"defaultChord":"Mod4+a"});
    assert_eq!(
        requested_chord(&json!({"action":"restore"}), &row)
            .unwrap()
            .1,
        Some("Mod4+a")
    );
    assert_eq!(
        requested_chord(&json!({"action":"disable"}), &row)
            .unwrap()
            .1,
        None
    );
    for bad in ["", "--release", "abc\n", &"a".repeat(513)] {
        assert!(requested_chord(&json!({"action":"set","chord":bad}), &row).is_err());
    }
}
