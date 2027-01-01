//! Exercise the visible and accessible connectivity states in real QML.
mod private_qml_root;
mod offline_quickshell;
use std::fs;
mod offscreen_shell;

#[test]
fn batch_rename() {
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
    fs::write(
        root.join("shell.qml"),
        include_str!("batch_rename_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display())),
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
            && combined.contains("BATCH_RENAME_QT_PASS")
            && ![
                "BATCH_RENAME_QT_FAIL ",
                "ReferenceError:",
                "TypeError:",
                "Binding loop",
                "Failed to load configuration",
                "Cannot assign",
                "ResourceWarning",
                "Exception ignored",
                "Accessible attached property must",
            ]
            .iter()
            .any(|marker| combined.contains(marker)),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}
