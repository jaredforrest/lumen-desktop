use super::*;
fn fixture(label: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("notification-{label}-{}", timestamp_ns().unwrap()));
    fs::create_dir(&path).unwrap();
    path
}
fn row(id: u32) -> Value {
    json!({"id":id,"app":"Fixture","desktop":"fixture.desktop",
        "summary":"Saved notification","body":"Retained history","icon":"dialog-information","image":"",
        "urgency":1,"resident":false,"transient":false,"timestamp":1791000000000_i64,"unread":true})
}
fn request() -> Notify {
    Notify {
        app: "Fixture".into(),
        replaces_id: 0,
        icon: String::new(),
        summary: "Example".into(),
        body: "Body".into(),
        actions: Vec::new(),
        desktop: String::new(),
        image: String::new(),
        urgency: 1,
        resident: false,
        transient: false,
        expire_timeout: -1,
        sender: ":1.22".into(),
    }
}
#[test]
fn missing_identity_is_filled_for_live_and_retained_notifications() {
    let root = fixture("identity");
    let mut core = Core::new(root.clone(), BTreeMap::new(), false).unwrap();
    for app in ["", "   ", "notify-send"] {
        let mut incoming = request();
        incoming.app = app.into();
        incoming.summary = "  ".into();
        core.notify(incoming).unwrap();
        let delivered = &core.rows[0];
        assert_eq!(delivered.app, "System Notifications");
        assert_eq!(delivered.summary, "Notification");
        assert_eq!(delivered.icon, "application");
        let mut saved = row(7);
        saved["app"] = json!(app);
        saved["desktop"] = json!("");
        saved["summary"] = json!(" ");
        saved["icon"] = json!("");
        let restored = restored_row(&saved).unwrap();
        assert_eq!(restored.app, delivered.app);
        assert_eq!(restored.summary, delivered.summary);
        assert_eq!(restored.icon, delivered.icon);
    }
    let mut incoming = request();
    incoming.app = "notify-send".into();
    incoming.desktop = "org.example.Editor".into();
    incoming.icon = "text-editor".into();
    core.notify(incoming).unwrap();
    assert_eq!(core.rows[0].app, "org.example.Editor");
    assert_eq!(core.rows[0].icon, "text-editor");
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn readable_sender_fallback_preserves_existing_delivery_policy() {
    let root = fixture("identity-policy");
    let mut core = Core::new(root.clone(), BTreeMap::new(), false).unwrap();
    core.set_policy("notify-send", "off").unwrap();
    let mut incoming = request();
    incoming.app = "notify-send".into();
    let (_, effects) = core.notify(incoming).unwrap();
    assert!(core.rows.is_empty());
    assert_eq!(effects.closed.len(), 1);
    core.set_policy("System Notifications", "banners").unwrap();
    let mut incoming = request();
    incoming.app = "notify-send".into();
    core.notify(incoming).unwrap();
    assert_eq!(core.rows.len(), 1);
    assert!(core.rows[0].banner);
    fs::remove_dir_all(root).unwrap();
}
mod recovery;
#[test]
fn policies_control_banners_without_moving_dnd_into_settings() {
    let root = fixture("policy");
    let mut core = Core::new(root.clone(), BTreeMap::new(), false).unwrap();
    core.notify(request()).unwrap();
    assert!(core.rows[0].banner);
    core.set_policy("Fixture", "silent").unwrap();
    core.notify(request()).unwrap();
    assert_eq!(core.rows.len(), 2);
    assert!(!core.rows[0].banner);
    core.set_policy("Fixture", "off").unwrap();
    let (_, effects) = core.notify(request()).unwrap();
    assert_eq!(core.rows.len(), 2);
    assert_eq!(effects.closed.len(), 1);
    core.command(&json!({"action":"dnd","enabled":true}), ":1.99", |_| true)
        .unwrap();
    assert!(core.dnd);
    assert!(core.state()["policies"]["Fixture"] == "off");
    let stored: Value =
        serde_json::from_slice(&fs::read(root.join("history.json")).unwrap()).unwrap();
    assert_eq!(stored["dnd"], true);
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn focus_exceptions_keep_other_banners_suppressed() {
    let root = fixture("focus");
    let mut core = Core::new(root.clone(), BTreeMap::new(), false).unwrap();
    core.command(
        &json!({"action":"focus","operation":"profile","profile":{"id":"work","name":"Work",
            "allowedApps":["calendar"],"allowCritical":false,"schedules":[]}}),
        ":1.1",
        |_| true,
    )
    .unwrap();
    core.command(&json!({"action":"focus","profile":"work"}), ":1.1", |_| {
        true
    })
    .unwrap();
    let mut blocked = request();
    blocked.app = "chat".into();
    core.notify(blocked).unwrap();
    assert!(!core.rows[0].banner);
    let mut allowed = request();
    allowed.app = "calendar".into();
    core.notify(allowed).unwrap();
    assert!(core.rows[0].banner);
    core.command(&json!({"action":"focus","profile":""}), ":1.1", |_| true)
        .unwrap();
    assert!(!core.rows[1].banner);
    fs::remove_dir_all(root).unwrap();
}
