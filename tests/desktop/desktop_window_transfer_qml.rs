//! Actual production QML plus disposable stdio ownership and failure cases.
mod captured_transport;
mod private_qml_root;
use std::fs;
#[test]
fn captured_desktop_window_transport() {
    let root = private_qml_root::create().unwrap();
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let requests = captured_transport::run(
            &root,
            captured_transport::Capture {
                fixture: include_str!("desktop_window_transfer_fixture.qml"),
                provider: "LUMEN_DESKTOP_TRANSFER_PROVIDER",
                bin: "lumen-window-overview",
                log_key: "LUMEN_TRANSFER_LOG",
                marker: "DESKTOP_WINDOW_TRANSFER",
            },
        )?;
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
