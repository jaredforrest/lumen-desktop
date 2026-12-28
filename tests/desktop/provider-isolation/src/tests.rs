use super::*;

#[test]
fn review_settings_persist_and_reject_unknown_sections() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("settings.json");
    fs::write(&path, r#"{"appearance":{"reduceMotion":false}}"#).unwrap();
    review_settings(
        &path,
        &[
            "set".into(),
            "appearance".into(),
            r#"{"reduceMotion":true}"#.into(),
        ],
    )
    .unwrap();
    let read: Value =
        serde_json::from_str(&review_settings(&path, &["read".into()]).unwrap()).unwrap();
    assert_eq!(read["appearance"]["reduceMotion"], true);
    review_settings(
        &path,
        &[
            "patch".into(),
            "appearance".into(),
            r#"{"reduceTransparency":true}"#.into(),
        ],
    )
    .unwrap();
    let read: Value =
        serde_json::from_str(&review_settings(&path, &["read".into()]).unwrap()).unwrap();
    assert_eq!(read["appearance"]["reduceMotion"], true);
    assert_eq!(read["appearance"]["reduceTransparency"], true);
    assert!(review_settings(&path, &["set".into(), "unknown".into(), "{}".into()]).is_err());
    let link = root.path().join("link.json");
    symlink(&path, &link).unwrap();
    assert!(review_settings(&link, &["read".into()]).is_err());
}
#[test]
fn review_displays_are_multiple_and_cannot_change_real_outputs() {
    let result: Value =
        serde_json::from_str(&review_displays(r#"{"action":"status"}"#).unwrap()).unwrap();
    assert_eq!(result["outputs"].as_array().unwrap().len(), 2);
    assert!(review_displays(r#"{"action":"apply"}"#).is_err());
}
#[test]
fn review_calendar_is_populated_and_read_only() {
    let input = r#"{"action":"list","month":"2026-11-01","selectedDate":"2026-11-03"}"#;
    let response: Value = serde_json::from_str(&populated_calendar(input).unwrap()).unwrap();
    assert_eq!(response["configured"], true);
    assert_eq!(response["events"].as_array().unwrap().len(), 6);
    assert!(
        response["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["date"] != e["endDate"])
    );
    assert!(
        response["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["startTime"] == "10:00")
    );
    assert!(response["monthEvents"].as_array().unwrap().len() > 20);
    assert!(
        response["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["allDay"] == true)
    );
    assert!(populated_calendar(r#"{"action":"create"}"#).is_err());
    assert!(
        populated_calendar(r#"{"action":"list","month":"2026-11-01","selectedDate":"2026-12-03"}"#)
            .is_err()
    );
}
#[test]
fn status_and_rejection() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(
        serve("vpn", root.path(), None, "{\"action\":\"status\"}")
            .unwrap()
            .trim()
            .parse::<Value>()
            .unwrap(),
        payload("vpn").unwrap()
    );
    assert!(serve("vpn", root.path(), None, "{\"action\":\"disconnect\"}").is_err());
    assert_eq!(
        serve("system", root.path(), Some("status"), "")
            .unwrap()
            .trim()
            .parse::<Value>()
            .unwrap(),
        payload("system").unwrap()
    );
    assert!(serve("system", root.path(), Some("disconnect"), "").is_err());
    let log = fs::read_to_string(root.path().join("vpn-provider-requests.jsonl")).unwrap();
    assert_eq!(log.lines().count(), 2);
}
#[test]
fn calendar_absent_account_contract() {
    let response: Value = serde_json::from_str(
        &calendar(r#"{"action":"load","month":"2026-10","selectedDate":"2026-10-25"}"#).unwrap(),
    )
    .unwrap();
    assert_eq!(
        response,
        json!({
            "configured":false,"events":[],"monthEvents":[],"days":[],"total":0,
            "providers":[],"month":"2026-10","date":"2026-10-25"
        })
    );
    assert!(calendar(r#"{"action":"account-list"}"#).is_err());
    assert_eq!(
        serde_json::from_str::<Value>(&calendar(r#"{"action":"list"}"#).unwrap()).unwrap()["month"],
        Value::Null
    );
}
#[test]
fn copy_and_seam_boundaries() {
    let root = tempfile::tempdir().unwrap();
    let shell = root.path().join("assets/shell");
    fs::create_dir_all(&shell).unwrap();
    for provider in &PROVIDERS {
        fs::write(
            shell.join(provider.filename),
            format!("command: [{}]", provider.needle),
        )
        .unwrap();
    }
    let binary = env::current_exe().unwrap();
    assert_eq!(
        isolate(&shell, root.path(), &binary)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(shell.join("VpnState.qml").is_file());
    assert!(
        !fs::read_to_string(shell.join("VpnState.qml"))
            .unwrap()
            .contains("lumen-vpn-control")
    );
    let other = root.path().join("other");
    fs::create_dir(&other).unwrap();
    assert!(isolate(&shell, &other, &binary).is_err());
}
#[test]
fn changed_seam_does_not_rewrite_either_target() {
    let root = tempfile::tempdir().unwrap();
    let shell = root.path().join("assets/shell");
    fs::create_dir_all(&shell).unwrap();
    fs::write(shell.join("VpnState.qml"), PROVIDERS[0].needle).unwrap();
    fs::write(shell.join("SystemState.qml"), "changed provider").unwrap();
    let before = fs::read(shell.join("VpnState.qml")).unwrap();
    assert!(isolate(&shell, root.path(), &env::current_exe().unwrap()).is_err());
    assert_eq!(fs::read(shell.join("VpnState.qml")).unwrap(), before);
    assert!(!root.path().join("vpn-unavailable-provider").exists());
}
#[test]
fn symlink_target_is_rejected() {
    let root = tempfile::tempdir().unwrap();
    let shell = root.path().join("assets/shell");
    fs::create_dir_all(&shell).unwrap();
    let external = root.path().join("original.qml");
    fs::write(&external, PROVIDERS[0].needle).unwrap();
    symlink(&external, shell.join("VpnState.qml")).unwrap();
    fs::write(shell.join("SystemState.qml"), PROVIDERS[1].needle).unwrap();
    assert!(isolate(&shell, root.path(), &env::current_exe().unwrap()).is_err());
    assert_eq!(fs::read(&external).unwrap(), PROVIDERS[0].needle.as_bytes());
}
