use super::commands::{membership_command, mode_command, select_command};
use super::watch::drag_state;
#[test]
fn presentation_requires_supported_fresh_unlocked_typed_capture() {
    let snapshot = serde_json::json!({"available":true,"presentationSupported":true,"locked":false,"enabled":false,
            "epoch":"owned-session","revision":7});
    let request =
        serde_json::json!({"epoch":"owned-session","revision":7,"windowMode":"one_at_a_time"});
    assert_eq!(
        mode_command(&snapshot, &request).unwrap(),
        "lumen_window groups 7 mode one_at_a_time"
    );
    for (key, value) in [
        ("epoch", serde_json::json!("replaced-session")),
        ("epoch", serde_json::Value::Null),
        ("revision", serde_json::json!(6)),
        ("revision", serde_json::json!(true)),
        ("windowMode", serde_json::json!("one_at_a_time; kill")),
        ("windowMode", serde_json::json!(true)),
        ("extra", serde_json::json!(true)),
    ] {
        let mut invalid = request.clone();
        invalid[key] = value;
        assert!(
            mode_command(&snapshot, &invalid).is_err(),
            "Accepted {invalid}"
        );
    }
    for (key, value) in [
        ("presentationSupported", serde_json::json!(false)),
        ("available", serde_json::json!(false)),
        ("locked", serde_json::json!(true)),
        ("locked", serde_json::Value::Null),
    ] {
        let mut invalid = snapshot.clone();
        invalid[key] = value;
        assert!(mode_command(&invalid, &request).is_err());
    }
    let mut all = request.clone();
    all["windowMode"] = serde_json::json!("all_together");
    assert_eq!(
        mode_command(&snapshot, &all).unwrap(),
        "lumen_window groups 7 mode all_together"
    );
}
use super::*;
#[test]
fn selected_group_requires_exact_capture() {
    let tree = json!({"window_groups":{"version":1,"enabled":true,"locked":false,"separate_displays":true,"revision":4,
                "groups":[{"id":7,"workspace":3,"selected":true,"suspended":false,"recent":9,
                "members":[{"id":11,"pid":22,"group_hidden":false}]}]}});
    let outputs = json!([{"name":"HDMI-A-1","active":true,"focused":true}]);
    let workspaces = json!([{"id":3,"output":"HDMI-A-1","visible":true}]);
    let version = json!({"native_window_group_selector":true,"native_window_group_membership":true,
            "lumen_session_lock":{"version":1,"available":true,"locked":false}});
    let state = project(&tree, &outputs, &workspaces, &version, "epoch").unwrap();
    let request = json!({"epoch":"epoch","revision":4,"workspace":3,"output":"HDMI-A-1","id":7});
    assert_eq!(
        select_command(&state, &request).unwrap(),
        "lumen_window groups 4 select-scoped 7 3 \"HDMI-A-1\""
    );
    assert!(
        select_command(
            &state,
            &json!({"epoch":"stale","revision":4,"workspace":3,"output":"HDMI-A-1","id":7})
        )
        .is_err()
    );
    let mut member = request.clone();
    member["id"] = json!(11);
    member["pid"] = json!(22);
    member["sourceGroup"] = json!(7);
    member["kind"] = json!("new");
    assert_eq!(
        membership_command(&state, &tree["window_groups"], &member).unwrap(),
        "lumen_window groups 4 remove-scoped 7 3 \"HDMI-A-1\" 11 22"
    );
    for bad in [json!(true), json!(0), json!(-1), json!("7"), json!({})] {
        let mut changed = request.clone();
        changed["id"] = bad;
        assert!(select_command(&state, &changed).is_err());
    }
    let mut changed = member.clone();
    changed["kind"] = json!("group");
    changed["groupId"] = json!(7);
    assert!(membership_command(&state, &tree["window_groups"], &changed).is_err());
    assert!(!drag_state(
        &json!([{"name":"seat0","lumen_drag":{"version":true,"serial":1,"active":true}}]),
        "seat0",
        &mut -1,
        &mut false
    ));
}

#[test]
fn visible_output_recent_order_and_lock_facts() {
    let group = |group_id, workspace, recent, selected| json!({"id":group_id,"workspace":workspace,"recent":recent,
            "selected":selected,"suspended":false,"members":[]});
    let tree = json!({"window_groups":{"version":1,"revision":8,"enabled":true,"locked":false,"separate_displays":true,
                "groups":[group(1,10,1,true),group(2,10,9,false),group(3,20,30,true)]}});
    let outputs = json!([{"name":"A","active":true,"focused":true},{"name":"B","active":true}]);
    let workspaces = json!([{"id":10,"output":"A","visible":true},{"id":11,"output":"A","visible":false},
            {"id":20,"output":"B","visible":true}]);
    let mut version = json!({"native_window_group_selector":true,"native_window_group_membership":true,
            "lumen_session_lock":{"version":1,"available":true,"locked":false}});
    let projected = project(&tree, &outputs, &workspaces, &version, "epoch").unwrap();
    assert_eq!(projected["outputs"][0]["groups"][0]["id"], 2);
    assert_eq!(projected["outputs"][1]["groups"][0]["id"], 3);
    assert_eq!(projected["focusedOutput"], "A");
    version["lumen_session_lock"]["locked"] = json!(true);
    assert_eq!(
        project(&tree, &outputs, &workspaces, &version, "epoch").unwrap()["locked"],
        true
    );
    version["lumen_session_lock"]["version"] = json!(true);
    assert!(project(&tree, &outputs, &workspaces, &version, "epoch").is_err());
}

#[test]
fn drag_snapshot_never_accepts_stale_or_foreign_seat() {
    let mut serial = -1;
    let mut active = false;
    assert!(!drag_state(
        &json!([{"name":"seat1","lumen_drag":{"version":1,"serial":3,"active":true}}]),
        "seat0",
        &mut serial,
        &mut active
    ));
    assert!(drag_state(
        &json!([{"name":"seat0","lumen_drag":{"version":1,"serial":3,"active":false}}]),
        "seat0",
        &mut serial,
        &mut active
    ));
    assert!(drag_state(
        &json!([{"name":"seat0","lumen_drag":{"version":1,"serial":2,"active":true}}]),
        "seat0",
        &mut serial,
        &mut active
    ));
    assert_eq!((serial, active), (3, false));
    assert!(!drag_state(
        &json!([{"name":"seat0","lumen_drag":{"version":true,"serial":4,"active":true}}]),
        "seat0",
        &mut serial,
        &mut active
    ));
    assert!(drag_state(
        &json!([{"name":"seat0","lumen_drag":{"version":1,"serial":4,"active":true}}]),
        "seat0",
        &mut serial,
        &mut active
    ));
    assert_eq!((serial, active), (4, true));
}
