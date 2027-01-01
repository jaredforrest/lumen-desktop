use super::*;

#[test]
fn store_rejects_unsafe_state_and_keeps_other_owner() {
    let root = env::temp_dir().join(format!("lumen-owned-geometry-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let store = Store::new(Some(root.clone()));
    let row = json!({"output":"A","x":10,"y":20,"width":400,"height":300});
    assert_eq!(store.put("settings.main", &row).unwrap(), true);
    assert_eq!(store.put("settings.main", &row).unwrap(), false);
    assert_eq!(store.get("settings.main").unwrap(), Some(row.clone()));
    assert_eq!(store.get("calendar.main").unwrap(), None);
    assert!(store.put("other", &row).is_err());
    fs::set_permissions(
        root.join("placements.json"),
        std::os::unix::fs::PermissionsExt::from_mode(0o644),
    )
    .unwrap();
    assert!(store.get("settings.main").is_err());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn records_and_published_preference_are_strict() {
    let valid = json!({"output":"HEADLESS-1","x":20,"y":30,"width":800,"height":600});
    assert_eq!(record(&valid).unwrap(), valid);
    for changed in [
        json!({"output":"HEADLESS-1","x":true,"y":30,"width":800,"height":600}),
        json!({"output":"HEADLESS-1","x":20.5,"y":30,"width":800,"height":600}),
        json!({"output":"HEADLESS-1","x":20,"y":30,"width":32769,"height":600}),
        json!({"output":"\n","x":20,"y":30,"width":800,"height":600}),
        json!({"output":"HEADLESS-1","x":20,"y":30,"width":800,"height":600,"pid":42}),
    ] {
        assert!(record(&changed).is_err());
    }
    assert!(owner_key("files.1").is_err());
    assert!(document(&json!({"version":true,"owners":{}})).is_err());
    assert!(document(&json!({"version":1,"owners":{"foreign":valid}})).is_err());
}

#[test]
fn restore_is_bounded_by_live_area_and_rejects_altered_roles() {
    let node = json!({"type":"floating_con","rect":{"x":50,"y":60,"width":802,"height":601},
            "window_rect":{"width":800,"height":600},"deco_rect":{"height":32},
            "lumen_relationships":{"parent_supported":true,"parent":null,"modal":false}});
    let workspace = json!({"name":"one","rect":{"x":960,"y":28,"width":800,"height":500}});
    let row = Row {
        node,
        workspace: Some(workspace),
        presentation_workspace: None,
        floating: true,
    };
    let saved = json!({"output":"HEADLESS-1","x":600,"y":500,"width":1200,"height":900});
    let plan = restore_plan(&row, &saved, (480, 320), (32, 32))
        .unwrap()
        .unwrap();
    assert_eq!(
        (plan["width"].as_i64(), plan["height"].as_i64()),
        (Some(766), Some(435))
    );
    assert!(plan["x"].as_i64().unwrap() >= 960 && plan["y"].as_i64().unwrap() >= 28);
    assert!(plan["x"].as_i64().unwrap() + plan["outerWidth"].as_i64().unwrap() <= 1760);
    assert!(plan["y"].as_i64().unwrap() + plan["outerHeight"].as_i64().unwrap() <= 528);
    for (field, value) in [
        ("lumen_state", json!({"zoomed":true})),
        ("fullscreen_mode", json!(1)),
        ("lumen_pair", json!({"survivor":true})),
        (
            "lumen_relationships",
            json!({"parent_supported":true,"parent":42}),
        ),
        (
            "lumen_relationships",
            json!({"parent_supported":true,"modal":true}),
        ),
    ] {
        let mut altered = row.clone();
        altered.node[field] = value;
        assert!(
            restore_plan(&altered, &saved, (480, 320), (0, 0))
                .unwrap()
                .is_none()
        );
        assert!(observed(&altered, "HEADLESS-1").unwrap().is_none());
    }
}
