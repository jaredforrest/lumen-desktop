//! Exercise the actual Dock JavaScript model through offscreen Quickshell.
mod private_qml_root;
use std::fs;
mod offscreen_environment;
use std::process::Command;


#[test]
fn dock_model() {
    let root = private_qml_root::create().unwrap();
    let result = (|| {
        fs::write(
            root.join("DockModel.js"),
            include_str!("../../res/lumen-desktop/shell/DockModel.js"),
        )?;
        fs::write(
            root.join("shell.qml"),
            include_str!("dock_model_fixture.qml"),
        )?;
        let mut command = Command::new("quickshell");
        command.arg("-p").arg(&root);
        offscreen_environment::configure(&mut command, &root, true)?;
        let mut child = command.spawn()?;
        offscreen_environment::finish(&mut child, 1000)?;
        let output = child.wait_with_output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{stdout}\n{stderr}");
        assert!(
            output.status.success()
                && combined.contains("PASS dynamic Dock")
                && !combined.contains("FAIL "),
            "quickshell status: {}\n{combined}",
            output.status
        );
        Ok::<(), std::io::Error>(())
    })();
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}
