use super::*;
#[test]
fn malformed_display_authority_and_preferences_are_rejected() {
    let outputs = vec![json!({"name":"A","active":true,"model":"Panel"})];
    let desired = preferences(&json!({})).unwrap();
    let native = json!({"version":1,"session":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","generation":"0",
            "available":true,"primary":"A","separateDisplays":true});
    let result = project(&native, &outputs, &desired, None).unwrap();
    assert_eq!(result["applied"], true);
    assert_eq!(result["independent"], true);
    for (field, value) in [
        ("version", json!(true)),
        ("session", json!("unknown")),
        ("generation", json!(1)),
        ("generation", json!("01")),
        ("generation", json!("18446744073709551616")),
        ("separateDisplays", json!("false")),
        ("available", json!(1)),
    ] {
        let mut bad = native.clone();
        bad[field] = value;
        assert!(
            project(&bad, &outputs, &desired, None).is_err(),
            "{field}: {bad}"
        );
    }
    for bad in [
        json!({"separateDisplays":1}),
        json!({"primaryDisplay":"connector:A"}),
        json!({"primaryDisplay":{"kind":"connector","name":"A","serial":"1"}}),
        json!({"primaryDisplay":{"kind":"display","make":"M","model":"P","serial":"Unknown"}}),
    ] {
        assert!(preferences(&bad).is_err(), "{bad}");
    }
}

#[test]
fn planning_retains_disconnected_members_and_repackages_migrated_desktops() {
    let old = vec![json!({"id":"one","members":{"connector:A":"a","connector:B":"b"}})];
    let outputs = vec![json!({"name":"A","active":true})];
    let same = vec![
        json!({"logicalId":"a","outputId":"connector:A","visible":true}),
        json!({"logicalId":"b","outputId":"connector:B","visible":false}),
    ];
    let retained = plan(old.clone(), &same, &outputs, false, || "new".into()).unwrap();
    assert_eq!(retained["cohorts"], json!(old));
    let migrated = vec![
        json!({"logicalId":"a","outputId":"connector:A","visible":true}),
        json!({"logicalId":"b","outputId":"connector:A","visible":false}),
    ];
    let result = plan(old.clone(), &migrated, &outputs, false, || {
        "new-context".into()
    })
    .unwrap();
    let assigned = result["cohorts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["members"]["connector:A"].as_str().unwrap())
        .collect::<HashSet<_>>();
    assert_eq!(assigned, HashSet::from(["a", "b"]));
    assert_eq!(result["created"], json!([]));
    assert_eq!(result["provenance"], json!(old));
}

#[test]
fn planning_refuses_ambiguous_visibility_without_mutating_inputs() {
    let outputs = vec![json!({"name":"A","active":true})];
    let desktops = vec![
        json!({"logicalId":"a","outputId":"connector:A","visible":true}),
        json!({"logicalId":"b","outputId":"connector:A","visible":true}),
    ];
    let original = desktops.clone();
    assert!(plan(vec![], &desktops, &outputs, true, || "new".into()).is_err());
    assert_eq!(desktops, original);
    let stable = vec![json!({"id":"one","members":{"connector:A":"a"}})];
    assert_eq!(
        plan(stable.clone(), &desktops[..1], &outputs, false, || "new"
            .into())
        .unwrap()["cohorts"],
        json!(stable)
    );
    assert_eq!(
        plan(
            vec![json!({"id":"one","members":{"connector:A":"retired"}})],
            &[],
            &[],
            false,
            || "unused".into()
        )
        .unwrap()["cohorts"],
        json!([])
    );
}

#[test]
fn projection_never_claims_unregistered_or_disconnected_primary() {
    let outputs = vec![
        json!({"name":"A","active":true,"rect":{"x":0,"y":0}}),
        json!({"name":"B","active":true,"rect":{"x":100,"y":0}}),
    ];
    let desired = preferences(
        &json!({"separateDisplays":false,"primaryDisplay":{"kind":"connector","name":"B"}}),
    )
    .unwrap();
    let native = json!({"version":1,"session":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","generation":"0",
            "available":true,"primary":"A","separateDisplays":false});
    let pending = project(&native, &outputs, &desired, None).unwrap();
    assert_eq!(pending["available"], true);
    assert_eq!(pending["applied"], false);
    let matched = project(
        &json!({"version":1,"session":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","generation":"0",
            "available":true,"primary":"B","separateDisplays":false}),
        &outputs,
        &desired,
        None,
    )
    .unwrap();
    assert_eq!(matched["applied"], true);
    let disconnected = project(&native, &outputs[1..], &desired, None).unwrap();
    assert_eq!(disconnected["available"], false);
    assert_eq!(disconnected["primary"], "");
    let legacy = project(&Value::Null, &outputs, &desired, None).unwrap();
    assert_eq!(legacy["nativeSupported"], false);
    assert_eq!(legacy["independent"], true);
    assert_eq!(legacy["applied"], false);
}
