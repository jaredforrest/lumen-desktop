//! Exercise QML's file-sharing intent with its actual JavaScript modules.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn file_share_intent() {
    let root = private_qml_root::create().unwrap();
    let result = exercise(&root);
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}

fn exercise(root: &std::path::Path) -> std::io::Result<()> {
    fs::write(
        root.join("FileShareIntent.js"),
        include_str!("../../res/lumen-desktop/shell/FileShareIntent.js"),
    )?;
    fs::write(
        root.join("FileIdentity.js"),
        include_str!("../../res/lumen-desktop/shell/FileIdentity.js"),
    )?;
    fs::write(
        root.join("shell.qml"),
        include_str!("file_share_intent_fixture.qml"),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell").args(["-p", root.to_str().unwrap()]),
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
            && combined.contains("PASS exact file-share intent")
            && !combined.contains("FAIL "),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}
