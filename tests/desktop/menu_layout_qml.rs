//! Exercise the actual QML menu partition model at collision boundaries.
mod private_qml_root;
use std::fs;
mod offscreen_environment;
use std::process::Command;

unsafe extern "C" { fn kill(pid: i32, signal: i32) -> i32; }

#[test]
fn menu_layout() {
    let root = private_qml_root::create().unwrap();
    let result = (|| {
        fs::write(
            root.join("MenuLayout.js"),
            include_str!("../../res/lumen-desktop/shell/MenuLayout.js"),
        )?;
        fs::write(
            root.join("shell.qml"),
            include_str!("menu_layout_fixture.qml"),
        )?;
        let mut command = Command::new("quickshell");
        command.arg("-p").arg(&root);
        offscreen_environment::configure(&mut command, &root, true)?;
        let mut child = command.spawn()?;
        offscreen_environment::poll_exit(&mut child, 1000)?;
        unsafe { kill(-(child.id() as i32), 9); }
        let output = child.wait_with_output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{stdout}\n{stderr}");
        assert!(
            output.status.success()
                && combined.contains("PASS menu layout partitions")
                && !combined.contains("FAIL "),
            "quickshell status: {}\n{combined}",
            output.status
        );
        Ok::<(), std::io::Error>(())
    })();
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}
