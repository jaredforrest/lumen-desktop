//! Run the real offscreen Quickshell desktop-action parser fixture.
mod private_qml_root;
use std::fs;
mod offscreen_environment;
use std::process::Command;

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

#[test]
fn desktop_actions() {
    let root = private_qml_root::create().unwrap();
    let result = (|| {
        write_fixture(&root)?;
        let mut command = Command::new("quickshell");
        command.arg("-p").arg(&root);
        offscreen_environment::configure(&mut command, &root, false)?;
        let mut child = command.spawn()?;
        offscreen_environment::poll_exit(&mut child, 1000)?;
        unsafe {
            kill(-(child.id() as i32), 9);
        }
        let output = child.wait_with_output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success()
                && stdout.contains("PASS launch actions")
                && !stderr.contains("FAIL "),
            "quickshell status: {}\nstdout: {stdout}\nstderr: {stderr}",
            output.status
        );
        Ok::<(), std::io::Error>(())
    })();
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}
fn write_fixture(root: &std::path::Path) -> std::io::Result<()> {
    fs::write(
        root.join("AppLaunch.qml"),
        include_str!("../../res/lumen-desktop/shell/AppLaunch.qml"),
    )?;
    fs::write(
        root.join("qmldir"),
        "singleton AppLaunch 1.0 AppLaunch.qml\n",
    )?;
    fs::write(
        root.join("shell.qml"),
        include_str!("app_launch_fixture.qml"),
    )?;
    let apps = root.join("data/applications");
    fs::create_dir_all(&apps)?;
    fs::write(
        apps.join("lumen-launch-test.desktop"),
        include_str!("app_launch_fixture.desktop"),
    )?;
    Ok(())
}
