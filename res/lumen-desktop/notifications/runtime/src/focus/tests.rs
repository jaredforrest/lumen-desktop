use super::*;
#[test]
fn focus_validates_profiles_and_overnight_schedules() {
    assert!(
        profile(
            &json!({"id":"work","name":"Work","schedules":[{"days":[0],"start":1380,"end":60}]})
        )
        .is_ok()
    );
    assert!(scheduled(
        &json!({"schedules":[{"days":[0],"start":1380,"end":60}]}),
        1,
        30
    ));
    assert!(!scheduled(
        &json!({"schedules":[{"days":[0],"start":1380,"end":60}]}),
        2,
        30
    ));
    assert!(profile(&json!({"id":"bad space","name":"Bad"})).is_err());
    for invalid in [
        json!({"id":"work","name":"Work","allowCritical":"yes"}),
        json!({"id":"work","name":"Work","allowedApps":[""]}),
        json!({"id":"work","name":"Work","schedules":[{"days":[true],"start":1,"end":2}]}),
        json!({"id":"work","name":"Work","schedules":[{"days":[1],"start":2,"end":2}]}),
    ] {
        assert!(profile(&invalid).is_err());
    }
}
#[test]
fn focus_persists_activation_and_exceptions() {
    let directory = std::env::temp_dir().join(format!("lumen-focus-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir(&directory).unwrap();
    let path = directory.join("focus.json");
    let mut focus = Focus::new(path.clone()).unwrap();
    assert!(focus.allows("chat", 1));
    focus.command(&json!({"profile":"work"})).unwrap();
    assert!(!focus.allows("chat", 1));
    focus
        .command(
            &json!({"operation":"profile","profile":{"id":"work","name":"Work",
            "allowedApps":["calendar"],"allowCritical":true,"schedules":[]}}),
        )
        .unwrap();
    assert!(focus.allows("calendar", 1));
    assert!(focus.allows("chat", 2));
    assert!(!focus.allows("chat", 1));
    let restored = Focus::new(path.clone()).unwrap();
    assert_eq!(restored.state()["active"], "work");
    focus
        .command(&json!({"profile":"work","seconds":3600}))
        .unwrap();
    focus.boot_deadline = boot_time() - 1.0;
    assert!(focus.expire().unwrap());
    assert!(focus.state()["scheduled"] == true);
    for invalid in [json!(true), json!(-1), json!(86401), json!(1.5)] {
        assert!(
            focus
                .command(&json!({"profile":"work","seconds":invalid}))
                .is_err()
        );
    }
    fs::remove_dir_all(directory).unwrap();
}
