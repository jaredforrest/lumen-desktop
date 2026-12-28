//! Exercise captured Trash confirmation tokens in production QML objects.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn trash_state() {
    let root = private_qml_root::create().unwrap();
    let result = exercise(&root);
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}

fn exercise(root: &std::path::Path) -> std::io::Result<()> {
    for (name, source) in [
        (
            "TrashActionsState.qml",
            include_str!("../../res/lumen-desktop/shell/TrashActionsState.qml"),
        ),
        (
            "TrashConfirmation.qml",
            include_str!("../../res/lumen-desktop/shell/TrashConfirmation.qml"),
        ),
        (
            "TrashResults.qml",
            include_str!("../../res/lumen-desktop/shell/TrashResults.qml"),
        ),
        (
            "DialogButton.qml",
            include_str!("../../res/lumen-desktop/shell/DialogButton.qml"),
        ),
        (
            "PanelLabel.qml",
            include_str!("../../res/lumen-desktop/shell/PanelLabel.qml"),
        ),
    ] {
        fs::write(root.join(name), source)?;
    }
    fs::write(
        root.join("qmldir"),
        concat!(
            "singleton Theme 1.0 Theme.qml\n",
            "TrashActionsState 1.0 TrashActionsState.qml\n",
            "TrashConfirmation 1.0 TrashConfirmation.qml\n",
            "TrashResults 1.0 TrashResults.qml\n",
            "DialogButton 1.0 DialogButton.qml\n",
            "PanelLabel 1.0 PanelLabel.qml\n",
        ),
    )?;
    fs::write(
        root.join("Theme.qml"),
        include_str!("trash_state_theme.qml"),
    )?;
    fs::write(
        root.join("shell.qml"),
        include_str!("trash_state_fixture.qml"),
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
            && combined.contains("PASS captured Trash confirmation")
            && !combined.contains("FAIL "),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}
