use super::*;

#[test]
fn capture_is_once_and_private() {
    let dir = env::temp_dir().join(format!("lumen-profile-test-{}", std::process::id()));
    private_dir(&dir).unwrap();
    assert!(claim(&dir.join("attempted")).unwrap());
    assert!(!claim(&dir.join("attempted")).unwrap());
    assert_eq!(
        fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(dir.join("attempted"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn resources_are_bounded_once_private_and_do_not_need_a_qml_profiler() {
    let root = env::temp_dir().join(format!("lumen-resources-test-{}", std::process::id()));
    private_dir(&root).unwrap();
    let ready = root.join("ready");
    fs::write(&ready, "another-boot").unwrap();
    let directory = root.join("capture");
    resources_capture(
        std::process::id(),
        &ready,
        &directory,
        "fixture-boot",
        Duration::ZERO,
    )
    .unwrap();
    let result: serde_json::Value =
        serde_json::from_str(&read(directory.join("result.json"))).unwrap();
    assert_eq!(result["ready"], false);
    assert_eq!(result["samples"], 1);
    let captured = read(directory.join("samples.jsonl"));
    let sample: serde_json::Value = serde_json::from_str(captured.trim()).unwrap();
    assert!(sample["services"].is_object());
    assert!(sample["system_services"].is_object());
    assert!(sample["shell_schedstat"].is_string());
    resources_capture(
        std::process::id(),
        &ready,
        &directory,
        "fixture-boot",
        Duration::ZERO,
    )
    .unwrap();
    assert_eq!(read(directory.join("samples.jsonl")), captured);
    for file in ["attempted", "metadata.json", "samples.jsonl", "result.json"] {
        assert_eq!(
            fs::metadata(directory.join(file))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    fs::write(&ready, "fixture-boot").unwrap();
    resources_capture(
        std::process::id(),
        &ready,
        &root.join("ready-capture"),
        "fixture-boot",
        Duration::ZERO,
    )
    .unwrap();
    let result: serde_json::Value =
        serde_json::from_str(&read(root.join("ready-capture/result.json"))).unwrap();
    assert_eq!(result["ready"], true);
    fs::remove_dir_all(root).unwrap();
}
