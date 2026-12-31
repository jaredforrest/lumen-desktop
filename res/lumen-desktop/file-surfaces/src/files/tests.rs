use super::*;
use std::os::unix::fs::symlink;

#[test]
fn listing_keeps_folders_first_and_exact_action_facts() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("Alpha")).unwrap();
    fs::write(root.path().join("beta.txt"), "private").unwrap();
    fs::write(root.path().join(".hidden"), "hidden").unwrap();
    symlink(root.path().join("beta.txt"), root.path().join("link")).unwrap();
    let value = listing(&json!({"path":root.path(),"action":"list"}), |request| {
            let path = Path::new(request["path"].as_str().unwrap());
            let info = fs::symlink_metadata(path).unwrap();
            Ok(json!({"identity":"fixture","renameFollow":"none","tags":[],"supported":true,"error":"",
                "linkState":{"directory":info.is_dir(),"link":info.file_type().is_symlink(),"linkStatus":"ok",
                    "linkError":""}}))
        }, || Ok(json!([]))).unwrap();
    let rows = value["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["name"], "Alpha");
    assert_eq!(rows[1]["name"], "beta.txt");
    assert_eq!(rows[1]["actionFacts"].as_array().unwrap().len(), 6);
    assert_eq!(rows[2]["link"], true);
    assert!(rows.iter().all(|row| row["name"] != ".hidden"));
}

#[test]
fn captured_listing_returns_folder_facts_and_rejects_a_changed_folder() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("child")).unwrap();
    let inspect = |request: &Value| {
        let info = fs::symlink_metadata(request["path"].as_str().unwrap()).unwrap();
        Ok(
            json!({"identity":"fixture","renameFollow":"none","tags":[],"supported":true,"error":"",
                "linkState":{"directory":info.is_dir(),"link":false,"linkStatus":"ok","linkError":""}}),
        )
    };
    let result = listing(
        &json!({"path":root.path(),"action":"column-list","captureDirectory":true}),
        inspect,
        || Ok(json!([])),
    )
    .unwrap();
    assert_eq!(
        result["folderFacts"],
        json!(Facts::read(root.path()).unwrap().wire())
    );
    assert_eq!(result["rows"][0]["name"], "child");
    let stale = json!({"path":root.path(),"action":"column-list","expectedFacts":["0","0","0","0","0","0"]});
    assert!(listing(&stale, inspect, || Ok(json!([]))).is_err());
}

#[test]
fn captured_listing_refuses_a_retargeted_directory_after_anchored_scan() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let root = tempfile::tempdir().unwrap();
    let selected = root.path().join("selected");
    fs::create_dir(&selected).unwrap();
    fs::write(selected.join("original.txt"), "original").unwrap();
    let expected = Facts::read(&selected).unwrap().wire();
    let switched = AtomicBool::new(false);
    let inspect = |request: &Value| {
        if !switched.swap(true, Ordering::SeqCst) {
            fs::rename(&selected, root.path().join("retired")).unwrap();
            fs::create_dir(&selected).unwrap();
            fs::write(selected.join("replacement.txt"), "replacement").unwrap();
        }
        let info = fs::symlink_metadata(request["path"].as_str().unwrap()).unwrap();
        Ok(
            json!({"identity":"fixture","renameFollow":"none","tags":[],"supported":true,"error":"",
                "linkState":{"directory":info.is_dir(),"link":false,"linkStatus":"ok","linkError":""}}),
        )
    };
    assert!(
        listing(
            &json!({"path":selected,"expectedFacts":expected}),
            inspect,
            || Ok(json!([]))
        )
        .is_err()
    );
    assert!(switched.load(Ordering::SeqCst));
}

#[test]
fn preferences_reject_invalid_destination_without_changing_saved_state() {
    let root = tempfile::tempdir().unwrap();
    preferences(
        &json!({"action":"save-preferences","preferences":{"view":"grid"}}),
        root.path(),
    )
    .unwrap();
    assert!(preferences(&json!({"action":"save-preferences","preferences":{
                "favorites":[{"name":"Bad","path":"relative"}]}}), root.path()).is_err());
    assert_eq!(
        preferences(&json!({"action":"preferences"}), root.path()).unwrap()["preferences"]["view"],
        "grid"
    );
}

#[test]
fn split_preferences_validate_atomically_and_survive_reload() {
    let root = tempfile::tempdir().unwrap();
    preferences(
            &json!({"action":"save-preferences","preferences":{"previewWidth":320,"columnWidths":[240,280,420],
                        "sort":"size"}}),
            root.path(),
        )
        .unwrap();
    let file = root.path().join("lumen-desktop/session/files.json");
    let original = std::fs::read(&file).unwrap();
    let loaded = preferences(&json!({"action":"preferences"}), root.path()).unwrap();
    assert_eq!(loaded["preferences"]["previewWidth"], 320);
    assert_eq!(
        loaded["preferences"]["columnWidths"],
        json!([240, 280, 420])
    );
    for invalid in [
        json!({"previewWidth":true}),
        json!({"previewWidth":159}),
        json!({"previewWidth":601}),
        json!({"columnWidths":[true]}),
        json!({"columnWidths":[159]}),
        json!({"columnWidths":[601]}),
        json!({"columnWidths":[240.5]}),
        json!({"columnWidths":{}}),
        json!({"columnWidths":vec![240;17]}),
    ] {
        assert!(
            preferences(
                &json!({"action":"save-preferences","preferences":invalid}),
                root.path()
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&file).unwrap(), original);
    }
    preferences(
        &json!({"action":"save-preferences","preferences":{"previewWidth":160,"columnWidths":[]}}),
        root.path(),
    )
    .unwrap();
    assert_eq!(
        preferences(&json!({"action":"preferences"}), root.path()).unwrap()["preferences"],
        json!({"previewWidth":160,"columnWidths":[],"sort":"size"})
    );
}
