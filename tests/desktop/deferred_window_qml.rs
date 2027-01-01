//! Check deferred windows and complete application-entry snapshots in real QML.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn deferred_window() {
    let root = private_qml_root::create().unwrap();
    let result = exercise(&root);
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}

fn exercise(root: &std::path::Path) -> std::io::Result<()> {
    let source_path = std::path::Path::new(file!()).canonicalize()?;
    let shell = source_path
        .ancestors()
        .nth(3)
        .ok_or_else(|| std::io::Error::other("Missing desktop fixture root"))?
        .join("res/lumen-desktop/shell");
    fs::write(
        root.join("TestWindow.qml"),
        "import QtQuick\nimport Quickshell\nFloatingWindow { required property int token; \
         visible:false; implicitWidth:80; implicitHeight:80; property int uses:0; function touch(){uses++;} }\n",
    )?;
    fs::write(
        root.join("TestPanel.qml"),
        "import QtQuick\nRectangle { required property int token; width:parent?parent.width/2:0; \
         height:20; property int uses:0; function touch(){uses++;} }\n",
    )?;
    fs::write(
        root.join("shell.qml"),
        include_str!("deferred_window_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display()))
            .replace(
                "TEST_DESKTOP_ENTRY",
                root.join("data/applications/fixture-0.desktop")
                    .to_str()
                    .unwrap(),
            )
            .replace(
                "TEST_PANEL",
                &format!("file:{}/TestPanel.qml", root.display()),
            )
            .replace(
                "TEST_WINDOW",
                &format!("file:{}/TestWindow.qml", root.display()),
            ),
    )?;
    let applications = root.join("data/applications");
    fs::create_dir_all(&applications)?;
    for index in 0..30 {
        fs::write(
            applications.join(format!("fixture-{index}.desktop")),
            format!("[Desktop Entry]\nType=Application\nName=Fixture {index}\nExec=true\n"),
        )?;
    }
    let output = offscreen_shell::run(
        Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .env("XDG_DATA_DIRS", root.join("data"))
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}/no-system", root.display()),
            )
            .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
            .env("PIPEWIRE_REMOTE", "no-pipewire"),
        root,
        1000,
    )?;
    verify(output)
}

fn verify(output: std::process::Output) -> std::io::Result<()> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success()
            && combined.contains("DEFERRED_WINDOW_PASS")
            && ![
                "DEFERRED_WINDOW_FAIL",
                "Failed to load",
                "TypeError:",
                "ReferenceError:"
            ]
            .iter()
            .any(|marker| combined.contains(marker)),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}
