use super::*;

#[test]
fn partial_observations_never_close_capability() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("report.json");
    let original = json!({
        "harnessPassed": true,
        "installedTools": {
            "/nix/store/fake-wordcraft-0.5.0/bin/wordcraft-cli": "000",
            "/nix/store/fake-gridcraft-0.5.0/bin/gridcraft-cli": "000",
            "/nix/store/fake-deckcraft-0.5.0/bin/deckcraft-cli": "000",
        },
        "capabilities": [
            {"id": "APP-OFFICE-01", "action": "create docx", "status": "fixture_verified"},
            {"id": "APP-OFFICE-02", "action": "ODS export", "status": "unsupported", "reason": "Data import only"},
            {"id": "APP-OFFICE-03", "action": "ODP export", "status": "provider_defect", "actualFormat": "deck-native"},
        ],
    });
    fs::write(&path, serde_json::to_vec(&original).unwrap()).unwrap();
    let before = fs::read(&path).unwrap();
    let result = generate(&path, &[]).unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    let records = result["records"].as_array().unwrap();
    assert_eq!(records.len(), 16);
    for record in records {
        assert_eq!(record["scope_complete"], false);
        assert!(
            ![
                "verified_compatible",
                "verified_reference",
                "dependency_blocked",
                "explicitly_excluded"
            ]
            .contains(&record["status"].as_str().unwrap())
        );
    }
    let sheet = records
        .iter()
        .find(|record| record["capability_id"] == "APP-OFFICE-02")
        .unwrap();
    assert_eq!(
        sheet["unsupported_actions"][0]["reason"],
        "Data import only"
    );
    let slides = records
        .iter()
        .find(|record| record["capability_id"] == "APP-OFFICE-03")
        .unwrap();
    assert_eq!(
        slides["compatibility_differences"][0]["actualFormat"],
        "deck-native"
    );
}

#[test]
fn unsuccessful_evidence_and_ambiguous_tools_are_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("report.json");
    fs::write(&path, br#"{"harnessPassed":false}"#).unwrap();
    assert!(generate(&path, &[]).is_err());
    fs::write(&path, br#"{"harnessPassed":true,"installedTools":{}}"#).unwrap();
    assert!(generate(&path, &[]).is_err());
}

#[test]
fn native_evidence_is_scoped_to_the_exact_provider() {
    let directory = tempfile::tempdir().unwrap();
    let cli = directory.path().join("cli.json");
    let gui = directory.path().join("sheet.json");
    fs::write(
        &cli,
        serde_json::to_vec(&json!({
            "harnessPassed": true,
            "installedTools": {
                "/nix/store/fake-wordcraft-0.5.0/bin/wordcraft-cli": "aaa",
                "/nix/store/fake-gridcraft-0.5.0/bin/gridcraft-cli": "bbb",
                "/nix/store/fake-deckcraft-0.5.0/bin/deckcraft-cli": "ccc"
            },
            "capabilities": []
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        &gui,
        serde_json::to_vec(&json!({
            "passed": true,
            "facts": {"native": {"executable": "/nix/store/fake/bin/.gridcraft-native"}},
            "checks": ["PDF Save", "PDF chooser Cancel"]
        }))
        .unwrap(),
    )
    .unwrap();
    let result = generate(&cli, &[gui]).unwrap();
    let records = result["records"].as_array().unwrap();
    let sheet = records
        .iter()
        .find(|record| {
            record["provider_app_id"] == "ai.storyteller.gridcraft"
                && record["capability_id"] == "WF-OFFICE-01"
        })
        .unwrap();
    assert!(
        sheet["supported_actions"]
            .as_array()
            .unwrap()
            .contains(&json!("PDF Save"))
    );
    assert!(!records.iter().any(|record| {
        record["provider_app_id"] != "ai.storyteller.gridcraft"
            && record["supported_actions"]
                .as_array()
                .is_some_and(|actions| actions.contains(&json!("PDF Save")))
    }));
    assert!(
        records
            .iter()
            .all(|record| record["scope_complete"] == false)
    );
}
