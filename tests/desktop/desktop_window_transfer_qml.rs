//! Actual production QML plus disposable stdio ownership and failure cases.
mod captured_transport;
mod private_qml_root;
use std::fs;
#[test]
fn captured_desktop_window_transport() {
    let root = private_qml_root::create().unwrap();
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let log = root.join("requests.jsonl");
        let output = captured_transport::run(
            &root,
            &log,
            include_str!("desktop_window_transfer_fixture.qml"),
            "LUMEN_DESKTOP_TRANSFER_PROVIDER",
            "lumen-window-overview",
            "LUMEN_TRANSFER_LOG",
        )?;
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.status.success()
                && combined.contains("DESKTOP_WINDOW_TRANSFER_PASS")
                && ![
                    "DESKTOP_WINDOW_TRANSFER_FAIL",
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
            5,
            "Unexpected retry/unsupported dispatch: {requests}"
        );
        for (line, epoch) in lines
            .iter()
            .zip(["valid", "stale", "malformed", "stall", "fresh"])
        {
            assert!(
                line.contains(&format!("\"foreign\":\"{epoch}\""))
                    && line.contains("\"action\":\"transfer\"")
                    && !line.contains("destinations")
                    && !line.contains("999")
                    && !line.contains("substituted"),
                "Captured request changed: {line}"
            );
        }
        Ok(())
    })();
    fs::remove_dir_all(&root).unwrap();
    result.unwrap();
}
