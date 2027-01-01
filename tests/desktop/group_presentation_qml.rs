//! Actual production QML plus disposable stdio ownership and failure cases.
mod captured_transport;
mod private_qml_root;
use std::fs;
#[test]
fn captured_group_presentation_transport() {
    let root = private_qml_root::create().unwrap();
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let requests = captured_transport::run(
            &root,
            captured_transport::Capture {
                fixture: include_str!("group_presentation_fixture.qml"),
                provider: "LUMEN_GROUP_PRESENTATION_PROVIDER",
                bin: "lumen-group-control",
                log_key: "LUMEN_GROUP_PRESENTATION_LOG",
                marker: "GROUP_PRESENTATION_QML",
            },
        )?;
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
