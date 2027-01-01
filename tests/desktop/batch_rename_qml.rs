//! Exercise batch rename in real QML.
mod files_qml_result;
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
    files_qml_result::verify(output, "BATCH_RENAME_QT_PASS", "BATCH_RENAME_QT_FAIL ")
}
