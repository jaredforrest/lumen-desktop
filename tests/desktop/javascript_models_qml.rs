//! Exercise desktop and file models in real QML.
mod private_qml_root;
mod offline_quickshell;
use std::fs;
mod offscreen_shell;

#[test]
fn javascript_models() {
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
    for entry in fs::read_dir(&shell)? {
        let entry = entry?;
        if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "js")
        {
            fs::copy(entry.path(), root.join(entry.file_name()))?;
        }
    }
    fs::write(
        root.join("DesktopModelChecks.qml"),
        include_str!("DesktopModelChecks.qml"),
    )?;
    fs::write(
        root.join("FileModelChecks.qml"),
        include_str!("FileModelChecks.qml"),
    )?;
    fs::write(
        root.join("shell.qml"),
        include_str!("javascript_models_fixture.qml"),
    )?;
    let output = offscreen_shell::run(
        &mut offline_quickshell::command(root),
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
            && combined.contains("PASS QML JavaScript model tests")
            && !combined.contains("FAIL "),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}
