//! Actual production QML plus disposable stdio ownership and failure cases.
mod captured_transport;
mod private_qml_root;
use std::fs;
#[test]
fn captured_group_presentation_transport() {
    let root = private_qml_root::create().unwrap();
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let log = root.join("requests.jsonl");
        let output = captured_transport::run(
            &root,
            &log,
            include_str!("group_presentation_fixture.qml"),
            "LUMEN_GROUP_PRESENTATION_PROVIDER",
            "lumen-group-control",
            "LUMEN_GROUP_PRESENTATION_LOG",
        )?;
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.status.success()
                && combined.contains("GROUP_PRESENTATION_QML_PASS")
                && ![
                    "GROUP_PRESENTATION_QML_FAIL",
                    "ReferenceError:",
                    "TypeError:",
                    "Binding loop",
                    "Failed to load configuration",
                    "Cannot assign",
                    "Unable to assign"
                ]
                .iter()
                .any(|marker| combined.contains(marker)),
            "{}\n{combined}",
            output.status
        );
        let requests = fs::read_to_string(log)?;
        let lines = requests.lines().collect::<Vec<_>>();
        assert_eq!(
            lines.len(),
            6,
            "Unexpected retry/unsupported dispatch: {requests}"
        );
        for (line, epoch) in
            lines
                .iter()
                .zip(["owned", "stale", "stale", "malformed", "stall", "fresh"])
        {
            assert!(
                line.contains(&format!("\"epoch\":\"{epoch}\""))
                    && line.contains("\"windowMode\":\"one_at_a_time\""),
                "Captured request changed: {line}"
            );
        }
        Ok(())
    })();
    fs::remove_dir_all(&root).unwrap();
    result.unwrap();
}
