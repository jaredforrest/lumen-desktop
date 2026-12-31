use super::*;
#[test]
fn schema_version_scope_corruption_and_witness_association_fail_closed() {
    let clients = clients();
    let mut lifecycle = Lifecycle::default();
    let n = nodes(&clients, 0);
    lifecycle.refresh(EPOCH, &n);
    lifecycle.observe_focus(&n);
    let root = Directory::new("scope");
    let mut store = ObservationStore::new(&root.0, EPOCH, BOOT).unwrap();
    store
        .save_state(&lifecycle.records(), &lifecycle.activation_history)
        .unwrap();
    let path = store.directory.join(format!("{EPOCH}.json"));
    let valid: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    check_corruption(&mut store, &path, &valid);
    let mut v2 = valid.clone();
    v2["version"] = json!(2);
    v2.as_object_mut().unwrap().remove("windowHistory");
    fs::write(&path, serde_json::to_vec(&v2).unwrap()).unwrap();
    let saved = store.load_state();
    assert_eq!(saved.processes.len(), 3);
    assert_eq!(saved.history, lifecycle.activation_history);
    assert_eq!(saved.windows.value(), json!([]));
    let mut legacy = valid.clone();
    legacy["version"] = json!(1);
    legacy.as_object_mut().unwrap().remove("activationHistory");
    legacy.as_object_mut().unwrap().remove("windowHistory");
    fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
    let saved = store.load_state();
    assert_eq!(saved.processes.len(), 3);
    assert!(saved.history.order().is_empty());
    let mut dead = valid;
    dead["processes"][0]["identity"]["start"] = json!(0);
    // A self-consistent stale record can parse, but cannot confer live order.
    let first = &dead["processes"][0];
    dead["activationHistory"] = json!([{"appId":first["apps"][0],
                "instanceIds":[lumen_application_lifecycle::mru::instance(&first["identity"])]}]);
    fs::write(&path, serde_json::to_vec(&dead).unwrap()).unwrap();
    let saved = store.load_state();
    let mut next = Lifecycle::default();
    next.recover(EPOCH, &saved.processes);
    next.activation_history = saved.history;
    next.prune();
    assert!(next.activation_history.order().is_empty());
}

#[test]
fn bounded_rank_budget_preserves_process_recovery_instead_of_overflowing_journal() {
    let apps = (0..8)
        .map(|i| format!("org.example.{i}.{}", "x".repeat(205)))
        .collect::<Vec<_>>();
    let records = (2..514)
        .map(|pid| json!({"identity":{"pid":pid,"start":10,"device":2,"inode":3},"apps":apps}))
        .collect::<Vec<_>>();
    let ids = records
        .iter()
        .map(|r| lumen_application_lifecycle::mru::instance(&r["identity"]))
        .collect::<Vec<_>>();
    let rows = apps
        .iter()
        .map(|app| json!({"appId":app,"instanceIds":ids}))
        .collect::<Vec<_>>();
    let mut history = History::default();
    for app in &apps {
        history.promote(app, &rows);
    }
    assert_eq!(history.order().len(), 4);
    let root = Directory::new("budget");
    let mut store = ObservationStore::new(&root.0, EPOCH, BOOT).unwrap();
    store.save_state(&records, &history).unwrap();
    let saved = store.load_state();
    assert_eq!(saved.processes.len(), 512);
    assert!(!saved.history.order().is_empty());
    assert!(saved.history.order().len() < 4);
    assert!(
        fs::metadata(store.directory.join(format!("{EPOCH}.json")))
            .unwrap()
            .len()
            <= 1024 * 1024
    );
}
fn check_corruption(store: &mut ObservationStore, path: &std::path::Path, valid: &Value) {
    for field in [
        "bootId",
        "epoch",
        "activationHistory",
        "windowHistory",
        "version",
    ] {
        let mut bad = valid.clone();
        bad[field] = match field {
            "activationHistory" => {
                json!([{"appId":"unobserved","instanceIds":valid["activationHistory"][0]["instanceIds"]}])
            }
            "version" => json!(4),
            "windowHistory" => {
                json!([{"conId":1,"foreignId":"surface","appId":"unobserved",
                            "instanceId":valid["activationHistory"][0]["instanceIds"][0]}])
            }
            _ => json!("changed"),
        };
        fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
        let saved = store.load_state();
        assert!(saved.processes.is_empty());
        assert!(saved.history.order().is_empty());
    }
}
