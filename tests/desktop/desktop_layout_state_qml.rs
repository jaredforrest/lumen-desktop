//! Exercise the visible and accessible connectivity states in real QML.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn desktop_layout_state() {
    let root = private_qml_root::create().unwrap();
    let result = exercise(&root);
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}

fn exercise(root: &std::path::Path) -> std::io::Result<()> {
    let source_path = std::path::Path::new(file!()).canonicalize()?;
    let shell = source_path
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("res/lumen-desktop/shell");
    let desktop = root.join("Desktop");
    fs::create_dir(&desktop)?;
    fs::write(desktop.join("one.txt"), "unchanged")?;
    fs::write(
        root.join("shell.qml"),
        include_str!("desktop_layout_state_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display()))
            .replace("LUMEN_DESKTOP_FOLDER", &desktop.display().to_string()),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}/no-system", root.display()),
            )
            .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
            .env("PIPEWIRE_REMOTE", "no-pipewire"),
        root,
        1000,
    )?;
    verify(output, &desktop)
}

fn verify(output: std::process::Output, desktop: &std::path::Path) -> std::io::Result<()> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success()
            && combined.contains("DESKTOP_LAYOUT_QT_PASS")
            && !combined.contains("DESKTOP_LAYOUT_QT_FAIL "),
        "quickshell status: {}\n{combined}",
        output.status
    );
    assert_eq!(fs::read_to_string(desktop.join("one.txt"))?, "unchanged");
    assert_eq!(fs::read_dir(desktop)?.count(), 1);
    Ok(())
}
