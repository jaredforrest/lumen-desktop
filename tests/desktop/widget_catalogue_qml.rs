//! Exercise the visible and accessible connectivity states in real QML.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn widget_catalogue() {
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
    fs::create_dir_all(root.join("state/lumen-desktop/session"))?;
    fs::write(
        root.join("shell.qml"),
        include_str!("widget_catalogue_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display())),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .env("XDG_STATE_HOME", root.join("state"))
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}/no-system", root.display()),
            )
            .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
            .env("PIPEWIRE_REMOTE", "no-pipewire"),
        root,
        1000,
    )?;
    verify(output, root)
}

fn verify(output: std::process::Output, root: &std::path::Path) -> std::io::Result<()> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success()
            && combined.contains("WIDGET_PASS")
            && ![
                "WIDGET_FAIL",
                "TypeError:",
                "ReferenceError:",
                "Binding loop",
                "Failed to load configuration"
            ]
            .iter()
            .any(|marker| combined.contains(marker)),
        "quickshell status: {}\n{combined}",
        output.status
    );
    let saved =
        fs::read_to_string(root.join("state/lumen-desktop/session/notification-centre.json"))?;
    assert!(
        saved.contains("\"desktopItems\":[") && saved.contains("\"test\":{\"x\":0.25,\"y\":0.5}"),
        "unexpected saved catalogue: {saved}"
    );
    Ok(())
}
