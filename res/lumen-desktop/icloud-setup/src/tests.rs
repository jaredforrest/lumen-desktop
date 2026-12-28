use super::sync::sync_failure;
use super::*;
use std::os::unix::fs::PermissionsExt;
#[test]
fn read_only_discovery_policy() {
    let root = env::temp_dir().join(format!("icloud-policy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let settings = root.join("icloud-settings");
    let config = settings.join("vdirsyncer.conf");
    let original = configuration(&root, &settings, "me@example.org", "/bin/secret-tool");
    assert_eq!(original.matches("read_only = true").count(), 2);
    assert_eq!(original.matches("collections = [\"from b\"]").count(), 2);
    assert!(original.contains("password.fetch") && !original.contains("password ="));
    private_write(&config, &original).unwrap();
    assert_eq!(
        fs::metadata(&config).unwrap().permissions().mode() & 0o777,
        0o600
    );
    validate_local_discovery(&config).unwrap();
    for changed in [
        original.replace("read_only = true", "read_only = false"),
        original.replace("[\"from b\"]", "[\"from a\"]"),
        original.replace("type = \"filesystem\"", "type = \"caldav\""),
        original.replace(
            &root.join("icloud").to_string_lossy().to_string(),
            "/different/location",
        ),
        format!("{original}\n[pair extra]\na=\"unsafe\"\n"),
    ] {
        private_write(&config, &changed).unwrap();
        assert!(validate_local_discovery(&config).is_err());
    }
    let _ = fs::remove_dir_all(root);
}
#[test]
fn errors_do_not_expose_diagnostics() {
    assert!(sync_failure("401 account@example.org secret").contains("401 Unauthorized"));
    assert!(!sync_failure("account@example.org secret").contains("example.org"));
}
#[test]
fn malformed_gui_request_does_not_create_settings() {
    let root = env::temp_dir().join(format!("lumen-icloud-invalid-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let settings = root.join("icloud-settings");
    for request in [
        json!({"email":"bad","password":"pw"}),
        json!({"email":"a@b","password":"\nsecret"}),
        json!([]),
        json!({"email":"a@b","password":""}),
    ] {
        assert!(setup_gui(&root, &settings, &request).is_err());
        assert!(!settings.exists());
    }
}
#[test]
fn existing_gui_account_cannot_silently_switch() {
    let root = env::temp_dir().join(format!("lumen-icloud-account-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let settings = root.join("icloud-settings");
    let config = settings.join("vdirsyncer.conf");
    let original = configuration(&root, &settings, "one@example.test", "/fixture/secret-tool");
    private_write(&config, &original).unwrap();
    let result = setup_gui(
        &root,
        &settings,
        &json!({"email":"two@example.test","password":"fixture"}),
    );
    assert!(result.unwrap_err().contains("existing iCloud account"));
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    fs::remove_dir_all(root).unwrap();
}
