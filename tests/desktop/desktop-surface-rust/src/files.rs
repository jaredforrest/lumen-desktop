use crate::harness::{Fixture, Options, Result, fail, pause, require, save, wait_true};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
fn number(value: &Value) -> Result<f64> {
    value
        .as_f64()
        .ok_or_else(|| fail("Missing numeric fixture state"))
}
fn rows(value: &Value) -> Result<&Vec<Value>> {
    value.as_array().ok_or_else(|| fail("Missing fixture rows"))
}
fn state(f: &Fixture, qml: &Path) -> Result<Value> {
    f.state(qml, "desktopFilesTest")
}
fn ipc(f: &Fixture, qml: &Path, method: &str, args: &[&str]) -> Result<String> {
    f.ipc(qml, "desktopFilesTest", method, args)
}
fn gesture(f: &mut Fixture, commands: &[(&str, u64)]) -> Result<()> {
    for (command, delay) in commands {
        f.pointer(&format!("{command}\n"))?;
        pause(*delay);
    }
    Ok(())
}
fn has_position(value: &Value) -> bool {
    value["layout"]["positions"]
        .as_object()
        .is_some_and(|map| !map.is_empty())
}
fn stack(value: &Value) -> Result<&Value> {
    rows(&value["items"])?
        .iter()
        .find(|item| item["stack"] == true)
        .ok_or_else(|| fail("Missing stack"))
}
fn at<'a>(value: &'a Value, index: usize) -> Result<&'a Value> {
    rows(value)?
        .get(index)
        .ok_or_else(|| fail("Missing desktop item"))
}
pub fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    let (folder, one, qml) = setup::launch(&mut f)?;
    setup::click(&mut f, &one, &qml)?;
    let mut dragged = Value::Null;
    if f.options.layout {
        let before = layout::move_item(&mut f, &qml)?;
        dragged = layout::verify_item(&mut f, &one, &qml, &before)?;
        if f.options.multi_drag {
            let old = layout::move_selection(&mut f, &qml)?;
            dragged = layout::verify_selection(&mut f, &folder, &one, &qml, &old)?;
        }
        layout::click_through(&mut f, &qml)?;
    }
    let renamed = setup::trash_escape(&mut f, &one, &qml)?;
    grouping(&mut f, &qml, &dragged)?;
    watch_and_trash(&mut f, &folder, &qml, &renamed)?;
    report(&mut f)
}
mod layout;
mod setup;
mod stack;

fn grouping(f: &mut Fixture, qml: &std::path::Path, dragged: &Value) -> Result<()> {
    if f.options.layout {
        stack::rename(f, qml, dragged)?;

        stack::expand(f, qml)?;

        if f.options.multi_drag {
            let old_stack = stack::move_group(f, qml)?;

            let positioned = stack::verify_group(f, qml, &old_stack)?;

            stack::regroup(f, qml, &positioned)?;
        }
        stack::clear(f, qml)?;
    }
    Ok(())
}

fn watch_and_trash(
    f: &mut Fixture,
    folder: &std::path::Path,
    qml: &std::path::Path,
    renamed: &std::path::Path,
) -> Result<()> {
    let new = f.desktop.join("new.txt");
    fs::write(&new, "watcher fixture")?;
    wait_true("File watcher add", || Ok(state(f, qml)?["count"] == 3))?;
    fs::remove_file(&new)?;
    wait_true("File watcher remove", || Ok(state(f, qml)?["count"] == 2))?;
    ipc(f, qml, "select", &["1"])?;
    ipc(f, qml, "askTrash", &[])?;
    require(renamed.exists(), "Trash dispatched before confirmation")?;
    ipc(f, qml, "confirmTrash", &[])?;
    wait_true("Confirmed Trash", || Ok(!renamed.exists()))?;
    require(folder.is_dir(), "Unselected Desktop folder changed")?;
    Ok(())
}

fn report(f: &mut Fixture) -> Result<()> {
    let mut checks = vec![
        "configured Desktop directory",
        "real bottom-layer click focus",
        "physical Delete and Escape confirmation",
        "rename",
        "live add/remove events",
        "explicit confirmed Trash",
        "unselected item preserved",
    ];
    if f.options.layout {
        checks.extend([
            "real pointer freeform drag persisted",
            "rename retained dragged identity",
            "empty area click-through",
            "kind stack real pointer expansion",
        ]);
    }
    if f.options.multi_drag {
        checks.extend([
            "real multi-item drag preserves offsets",
            "whole expanded stack pointer drag",
            "stack position survives grouping switch",
        ]);
    }
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":checks}),
    )?;
    Ok(())
}
