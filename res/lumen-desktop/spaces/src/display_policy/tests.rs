use super::*;
#[test]
fn preferred_identity_survives_disconnection_with_deterministic_fallback() {
    let outputs = vec![
        json!({"name":"B","make":"Acme","model":"Panel","serial":"42","active":true,"rect":{"x":200,"y":0}}),
        json!({"name":"A","active":true,"rect":{"x":0,"y":0}}),
    ];
    let desired = preferences(
        &json!({"separateDisplays":false,"primaryDisplay":{"kind":"connector","name":"Gone"}}),
    )
    .unwrap();
    let native = json!({"version":1,"session":"0123456789abcdef0123456789abcdef","generation":"1","available":true,
            "separateDisplays":false,"primary":"A"});
    let value = project(&native, &outputs, &desired, None).unwrap();
    assert_eq!(value["applied"], true);
    assert_eq!(value["primaryDisplay"]["name"], "Gone");
    assert_eq!(value["primary"], "A");
    assert_eq!(value["outputs"][0]["identity"]["kind"], "display");
}

#[test]
fn coupled_planner_preserves_visible_composition_and_refuses_duplicate_ids() {
    let outputs = vec![
        json!({"name":"A","active":true}),
        json!({"name":"B","active":true}),
    ];
    let desktops = vec![
        json!({"logicalId":"a1","outputId":"connector:A","visible":false}),
        json!({"logicalId":"a2","outputId":"connector:A","visible":true}),
        json!({"logicalId":"b1","outputId":"connector:B","visible":true}),
    ];
    let mut ids = ["cohort1", "cohort2", "new-desktop"].into_iter();
    let result = plan(vec![], &desktops, &outputs, true, || {
        ids.next().unwrap().into()
    })
    .unwrap();
    assert_eq!(result["cohorts"][0]["members"]["connector:A"], "a2");
    assert_eq!(result["cohorts"][0]["members"]["connector:B"], "b1");
    assert_eq!(result["created"].as_array().unwrap().len(), 1);
    assert!(plan(vec![], &desktops, &outputs, false, || "same".into()).is_err());
}

#[test]
fn display_identity_and_primary_selection_are_typed_and_stable() {
    assert_eq!(
        display_identity(&json!({"name":"A","make":"Maker","model":"Écran","serial":"abc"}))
            .unwrap(),
        "display:[\"Maker\",\"Écran\",\"abc\"]"
    );
    assert!(identity_record("connector:A\n").is_err());
    assert!(identity_record("display:[\"x\", \"y\", \"1\"]").is_err());
    assert!(identity_record("display:[\"x\",\"y\",\"0\"]").is_err());
    let outputs = vec![
        json!({"name":"right","active":true,"focused":true,"rect":{"x":100}}),
        json!({"name":"left","active":true,"rect":{"x":0}}),
    ];
    assert_eq!(
        primary(None, None, &outputs).unwrap().unwrap()["name"],
        "left"
    );
    assert_eq!(
        primary(Some("connector:right"), None, &outputs)
            .unwrap()
            .unwrap()["name"],
        "right"
    );
    assert!(primary(None, None, &[outputs[0].clone(), outputs[0].clone()]).is_err());
    let enriched =
        json!({"name":"right","make":"Maker","model":"Panel","serial":"123","active":true});
    assert_eq!(
        primary(Some("connector:right"), None, &[enriched])
            .unwrap()
            .unwrap()["name"],
        "right"
    );
}

#[test]
fn coupled_plan_repackages_after_output_loss_and_rejects_capacity_growth() {
    let old = vec![json!({"id":"one","members":{"connector:A":"a","connector:B":"b"}})];
    let rows = vec![
        json!({"logicalId":"a","outputId":"connector:A","visible":true}),
        json!({"logicalId":"b","outputId":"connector:A","visible":false}),
    ];
    let result = plan(
        old.clone(),
        &rows,
        &[json!({"name":"A","active":true})],
        false,
        || "new".into(),
    )
    .unwrap();
    assert_eq!(result["created"], json!([]));
    assert_eq!(result["provenance"], json!(old));
    let members = result["cohorts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["members"]["connector:A"].as_str().unwrap())
        .collect::<HashSet<_>>();
    assert_eq!(members, HashSet::from(["a", "b"]));
    let crowded=(0..63).map(|index|json!({"logicalId":index.to_string(),"outputId":"connector:A","visible":index==0}))
        .chain(
            std::iter::once(json!({"logicalId":"b","outputId":"connector:B","visible":true}))).collect::<Vec<_>>();
    assert!(
        plan(
            vec![],
            &crowded,
            &[
                json!({"name":"A","active":true}),
                json!({"name":"B","active":true})
            ],
            true,
            || uuid::Uuid::new_v4().to_string()
        )
        .unwrap_err()
        .contains("budget")
    );
}

mod planning;
