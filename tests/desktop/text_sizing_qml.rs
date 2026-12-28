//! Verify enlarged labels and live text-size reset in real controls.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn text_sizing() {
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
    let appearance = root.join("appearance.json");
    fs::write(
        &appearance,
        std::env::var("LUMEN_TEST_TEXT_SCALE_STATE").expect("Nix test appearance JSON"),
    )?;
    fs::write(
        root.join("shell.qml"),
        include_str!("text_sizing_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display())),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}/no-system", root.display()),
            )
            .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
            .env("PIPEWIRE_REMOTE", "no-pipewire")
            .env("LUMEN_APPEARANCE_STATE", appearance),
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
            && combined.contains("PASS enlarged control labels")
            && !combined.contains("FAIL "),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}
