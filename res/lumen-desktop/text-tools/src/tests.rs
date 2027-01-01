use super::*;
#[test]
fn menu_labels_preserve_escaped_underscores() {
    assert_eq!(menu::clean_label("_File"), "File");
    assert_eq!(menu::clean_label("Save__As"), "Save_As");
}
#[test]
fn lookup_rejects_command_payloads() {
    assert!(editing::valid_lookup("don't know"));
    assert!(!editing::valid_lookup("x; rm -rf /"));
}
#[test]
fn language_choices_match_desktop_settings() {
    assert_eq!(language(None).unwrap(), "en_GB");
    assert_eq!(language(Some("en_US")).unwrap(), "en_US");
    assert!(language(Some("fr_FR")).is_err());
}
#[test]
fn shortcuts_reject_invalid_slots_before_settings_write() {
    assert_eq!(
        handle(&json!({"action":"save-shortcut","slot":0,"app":"Fixture","path":"File/Save"}))
            .unwrap_err(),
        "Choose a slot, application and exact menu path such as File/Save"
    );
}
#[test]
fn snippet_storage_preserves_literal_text() {
    let root = env::temp_dir().join(format!("text-tools-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let handle = |data: &Value| dispatch(data, || Ok(root.join("lumen-desktop/content/snippets.json")));
    let payload = "Literal $HOME `command`\nSecond line";
    assert_eq!(
        handle(&json!({"action":"save","name":";test","text":payload})).unwrap()["snippets"][0]["text"],
        payload
    );
    assert_eq!(
        handle(&json!({"action":"delete","name":";test"})).unwrap()["snippets"],
        json!([])
    );
    fs::remove_dir_all(root).unwrap();
}
