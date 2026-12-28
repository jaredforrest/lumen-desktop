use super::*;

pub(super) fn rename(f: &mut Fixture, qml: &std::path::Path, dragged: &Value) -> Result<()> {
    wait_true("Renamed layout row", || {
        Ok(at(&state(f, qml)?["items"], 1)?["row"]["name"] == "renamed.txt")
    })?;
    let value = state(f, qml)?;
    let item = at(&value["items"], 1)?;
    require(
        item["key"] == dragged["key"] && (number(&item["x"])? - number(&dragged["x"])?).abs() < 1.0,
        "Rename changed dragged identity",
    )?;
    Ok(())
}

pub(super) fn expand(f: &mut Fixture, qml: &std::path::Path) -> Result<()> {
    ipc(f, qml, "group", &["kind"])?;
    wait_true("Kind stack", || Ok(stack(&state(f, qml)?).is_ok()))?;
    let value = state(f, qml)?;
    let rect = &value["geometry"];
    let group = stack(&value)?;
    f.cursor(
        (number(&rect["x"])? + number(&group["x"])? + 50.0) as i64,
        (number(&rect["y"])? + number(&group["y"])? + 40.0) as i64,
    )?;
    gesture(f, &[("m 1 1", 150), ("p", 150), ("r", 150)])?;
    wait_true("Stack expansion", || {
        Ok(rows(&state(f, qml)?["items"])?.len() == 3)
    })?;
    f.screenshot("expanded-stack.png", false)?;
    Ok(())
}

pub(super) fn move_group(f: &mut Fixture, qml: &std::path::Path) -> Result<Value> {
    pause(700);
    let value = state(f, qml)?;
    let old_stack = stack(&value)?.clone();
    let rect = &value["geometry"];
    f.cursor(
        (number(&rect["x"])? + number(&old_stack["x"])? + 50.0) as i64,
        (number(&rect["y"])? + number(&old_stack["y"])? + 40.0) as i64,
    )?;
    gesture(
        f,
        &[
            ("m 1 1", 150),
            ("p", 150),
            ("m -30 20", 150),
            ("m -200 120", 200),
            ("r", 0),
        ],
    )?;
    wait_true("Stack position", || {
        Ok(state(f, qml)?["layout"]["stacks"]
            .as_object()
            .is_some_and(|map| !map.is_empty()))
    })?;
    Ok(old_stack)
}

pub(super) fn child_offset(value: &Value, new_stack: &Value) -> Result<()> {
    let child = rows(&value["items"])?
        .iter()
        .find(|item| item["parentStack"] == new_stack["key"])
        .ok_or("Missing stack child")?;
    require(
        (number(&child["x"])? - number(&new_stack["x"])?).abs() < 1.0
            && number(&child["y"])? > number(&new_stack["y"])?,
        "Stack child offset",
    )?;
    Ok(())
}

pub(super) fn verify_group(
    f: &mut Fixture,
    qml: &std::path::Path,
    old_stack: &Value,
) -> Result<Value> {
    let value = state(f, qml)?;
    let positioned = value["layout"]["stacks"].clone();
    let new_stack = stack(&value)?;
    require(
        number(&new_stack["x"])? < number(&old_stack["x"])? - 100.0
            && number(&new_stack["y"])? > number(&old_stack["y"])? + 50.0,
        "Stack did not move",
    )?;
    stack::child_offset(&value, new_stack)?;

    Ok(positioned)
}

pub(super) fn regroup(f: &mut Fixture, qml: &std::path::Path, positioned: &Value) -> Result<()> {
    ipc(f, qml, "group", &["none"])?;
    wait_true("Group none", || {
        Ok(state(f, qml)?["layout"]["grouping"] == "none")
    })?;
    ipc(f, qml, "group", &["kind"])?;
    wait_true("Group kind", || {
        Ok(state(f, qml)?["layout"]["grouping"] == "kind")
    })?;
    require(
        state(f, qml)?["layout"]["stacks"] == *positioned,
        "Stack position lost across grouping",
    )?;
    f.screenshot("stack-dragged.png", false)?;
    Ok(())
}

pub(super) fn clear(f: &mut Fixture, qml: &std::path::Path) -> Result<()> {
    ipc(f, qml, "group", &["none"])?;
    wait_true("Group cleared", || {
        Ok(state(f, qml)?["layout"]["grouping"] == "none")
    })?;
    Ok(())
}
