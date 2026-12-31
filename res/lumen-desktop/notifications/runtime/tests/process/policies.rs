use super::{Proxy, command, json, notify, snapshot, wait_policy};
pub(super) async fn check(standard: &Proxy<'_>, ui: &Proxy<'_>) {
    focus(standard, ui).await;
    command(
        &ui,
        json!({"action":"policy","app":"Fixture","policy":"silent"}),
    )
    .await
    .unwrap();
    wait_policy(&ui, "Fixture", "silent").await;
    let silent = notify(&standard, "Fixture", 0, "Silent", "", &[], None).await;
    assert_eq!(
        snapshot(&ui).await["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == silent)
            .unwrap()["banner"],
        false
    );
    command(
        &ui,
        json!({"action":"policy","app":"Fixture","policy":"off"}),
    )
    .await
    .unwrap();
    wait_policy(&ui, "Fixture", "off").await;
    let count = snapshot(&ui).await["rows"].as_array().unwrap().len();
    notify(&standard, "Fixture", 0, "Off", "", &[], None).await;
    assert_eq!(snapshot(&ui).await["rows"].as_array().unwrap().len(), count);
    let before = snapshot(&ui).await;
    assert!(
        command(
            &ui,
            json!({"action":"seen","instance":before["instance"],"expires":1})
        )
        .await
        .is_err()
    );
    command(
        &ui,
        json!({"action":"seen","instance":before["instance"],"expires":before["commandUntil"]}),
    )
    .await
    .unwrap();
    assert_eq!(snapshot(&ui).await["rows"][0]["unread"], false);
}
async fn focus(standard: &Proxy<'_>, ui: &Proxy<'_>) {
    command(
        &ui,
        json!({"action":"focus","operation":"profile","profile":{"id":"work","name":"Work",
                "allowedApps":["calendar"],"allowCritical":false,"schedules":[]}}),
    )
    .await
    .unwrap();
    command(&ui, json!({"action":"focus","profile":"work"}))
        .await
        .unwrap();
    assert_eq!(snapshot(&ui).await["focus"]["active"], "work");
    let blocked = notify(
        &standard,
        "chat",
        0,
        "Blocked banner",
        "",
        &[],
        Some("chat"),
    )
    .await;
    assert_eq!(
        snapshot(&ui).await["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == blocked)
            .unwrap()["banner"],
        false
    );
    let allowed = notify(
        &standard,
        "calendar",
        0,
        "Allowed banner",
        "",
        &[],
        Some("calendar"),
    )
    .await;
    assert_eq!(
        snapshot(&ui).await["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == allowed)
            .unwrap()["banner"],
        true
    );
    command(&ui, json!({"action":"dnd","enabled":false}))
        .await
        .unwrap();
    assert_eq!(snapshot(&ui).await["focus"]["active"], "");
}
