use super::*;
#[test]
fn xwayland_application_identity_uses_class_without_trusting_a_pid() {
    let node = json!({"shell":"xwayland","window_properties":{"class":"codex-desktop"},"pid":12});
    assert_eq!(application_id(&node), Some("codex-desktop"));
    assert!(verified_window_pid(&node).is_err());
    assert!(verified_window_pid(&json!({"shell":"unknown","pid":12})).is_err());
}
#[test]
fn invalid_tokens_and_tree_facts_fail_closed() {
    for value in ["", "../../etc/passwd", "1234", "g".repeat(32).as_str()] {
        assert!(!valid_token(value));
    }
    assert!(window_nodes(&json!({"id":1,"nodes":[{"id":2},{"id":2}]})).is_err());
    assert!(window_nodes(&json!({"id":1,"nodes":{}})).is_err());
}
#[test]
fn receipt_is_private_bounded_and_one_use() {
    let root = std::env::temp_dir().join(format!(
        "lumen-force-quit-test-{}-{}",
        std::process::id(),
        token().unwrap()
    ));
    let control = Control::new(root.clone()).unwrap();
    let name = token().unwrap();
    let path = control.receipt(&name).unwrap();
    let receipt = json!({"version":1,"created":now(),"epoch":"fixture",
            "windows":[{"id":4,"pid":5,"app_id":"org.example.App"}],
            "processes":[{"pid":5,"start":1,"device":2,"inode":3}]});
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .unwrap();
    serde_json::to_writer(&mut file, &receipt).unwrap();
    drop(file);
    assert_eq!(control.read(&name).unwrap(), receipt);
    let mut corrupt = receipt.clone();
    corrupt["processes"][0]["pid"] = json!(6);
    fs::write(&path, serde_json::to_vec(&corrupt).unwrap()).unwrap();
    assert!(control.read(&name).is_err());
    fs::remove_file(&path).unwrap();
    let outside = root.join("outside");
    fs::write(&outside, serde_json::to_vec(&receipt).unwrap()).unwrap();
    std::os::unix::fs::symlink(&outside, &path).unwrap();
    assert!(control.read(&name).is_err());
    assert!(control.cancel(&name).is_ok());
    assert_eq!(
        fs::read(&outside).unwrap(),
        serde_json::to_vec(&receipt).unwrap()
    );
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn pidfd_targets_only_disposable_child() {
    let mut child = Command::new("sleep").arg("30").spawn().unwrap();
    let observed = identity(child.id() as u64).unwrap();
    assert_eq!(observed["pid"], child.id());
    let handle = pidfd(child.id() as u64).unwrap();
    assert_eq!(identity(child.id() as u64).unwrap(), observed);
    assert!(terminate(&handle).unwrap());
    let status = child.wait().unwrap();
    assert!(!status.success());
}
