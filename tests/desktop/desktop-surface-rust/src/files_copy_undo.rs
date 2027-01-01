//! Actual native URI Copy, physical Files Ctrl+Z, then the existing Put Back service route.
use crate::{
    files_drag::{file_uri, offer, origin, state},
    harness::{Fixture, Result, pause, require, save, wait_true},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
fn job(value: &Value, operation: &str) -> Option<Value> {
    value["jobs"]
        .as_array()?
        .iter()
        .find(|item| item["operation"] == operation)
        .cloned()
}
fn focused(value: &Value, title: &str) -> bool {
    if value["name"] == title && value["focused"] == true {
        return true;
    }
    ["nodes", "floating_nodes"].iter().any(|key| {
        value[*key]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|child| focused(child, title)))
    })
}
pub fn run(f: &mut Fixture, qml: &Path, peer: &Path, folder: &Path, incoming: &Path) -> Result<()> {
    let destination = copy::prepare(f, folder)?;
    let folder = destination.as_path();
    copy::open_destination(f, qml, folder)?;
    let original = incoming.join("copy undo # café.txt");
    let output = folder.join(original.file_name().ok_or("Incoming basename")?);
    let payload = b"Native Copy Undo retains the original source.\n";
    fs::write(&original, payload)?;
    let receipt = copy::send(f, (qml, peer), &original, &output, payload)?;
    let before = copy::verify_copy(f, qml)?;
    focus_and_undo(f, qml, &output, &before)?;
    let after = recovery::verify_undo(f, qml, &original, &output, payload)?;
    let (undo, recovery, trash) = recovery::locate(f, payload, &after)?;
    let (info, record) = recovery::check_record(&output, &recovery, &trash)?;
    recovery::verify_message(f, &after, &undo, (&recovery, &info), &record)?;
    recovery::select(f, qml, &recovery)?;
    let restored = recovery::restore(f, qml, &output)?;
    recovery::verify_restored(
        f,
        folder,
        (&original, &output, payload),
        (&recovery, &info),
        (&receipt, &restored),
    )?;
    println!(
        "PASS native Copy, physical Files Ctrl+Z, standard Trash and selected-token Put Back service outcome"
    );
    Ok(())
}
mod copy;
mod recovery;

fn focus_and_undo(
    f: &mut Fixture,
    qml: &Path,
    output: &std::path::Path,
    before: &Value,
) -> Result<()> {
    copy::focus(f, qml, output, before)?;

    copy::await_focus(f, qml)?;

    copy::undo(f, qml)?;

    Ok(())
}
