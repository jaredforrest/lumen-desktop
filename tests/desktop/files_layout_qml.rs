//! Exercise the visible and accessible connectivity states in real QML.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn files_layout() {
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
    for name in ["First", "Second", "Third"] {
        let folder = root.join(name);
        fs::create_dir(&folder)?;
        fs::write(folder.join("selected.txt"), format!("fixture {name}"))?;
    }
    fs::write(
        root.join("shell.qml"),
        include_str!("files_layout_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display()))
            .replace("LUMEN_FILES_BASE", &root.display().to_string()),
    )?;
    let output = offscreen_shell::run(Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .env("LUMEN_FILE_SERVICE", "0")
            .env("LUMEN_FILE_ICON_OVERRIDES",
                format!(r#"{{".fixture":"file:{}/icons/folder.svg",".broken":"file:{}/missing-icon.svg"}}"#,
                    shell.display(),root.display()))
            .env("LUMEN_LAUNCH_SCOPES", "0")
            .env("XDG_STATE_HOME", root.join("state"))
            .env("DBUS_SYSTEM_BUS_ADDRESS", format!("unix:path={}/no-system", root.display()))
            .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
            .env("PIPEWIRE_REMOTE", "no-pipewire"), &root, 3000)?;
    verify(output)
}

fn verify(output: std::process::Output) -> std::io::Result<()> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success()
            && combined.contains("FILES_LAYOUT_PASS")
            && ![
                "FILES_LAYOUT_FAIL",
                "ReferenceError:",
                "TypeError:",
                "Binding loop",
                "Failed to load configuration",
                "Cannot assign"
            ]
            .iter()
            .any(|marker| combined.contains(marker)),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}
