//! Exercise the visible and accessible connectivity states in real QML.
mod private_qml_root;
use std::fs;
mod offscreen_environment;
mod offline_quickshell;

unsafe extern "C" { fn kill(pid: i32, signal: i32) -> i32; }

#[test]
fn captured_action_intent() {
    let root = private_qml_root::create().unwrap();
    let result = (|| {
        let source_path = std::path::Path::new(file!()).canonicalize()?;
        let shell = source_path.parent().unwrap().parent().unwrap().parent().unwrap().join("res/lumen-desktop/shell");
        fs::write(
            root.join("shell.qml"),
            include_str!("captured_action_intent_fixture.qml")
                .replace("LUMEN_ASSETS", &format!("file:{}", shell.display())),
        )?;
        let mut command = offline_quickshell::command(&root);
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
                && combined.contains("PASS captured pointer, cancellation, keyboard and provider identities")
                && !combined.contains("FAIL "),
            "quickshell status: {}\n{combined}",
            output.status
        );
        Ok::<(), std::io::Error>(())
    })();
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}
