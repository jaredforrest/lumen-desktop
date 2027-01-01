use super::*;

pub(super) fn navigate_origin(f: &mut Fixture, id: u64) -> Result<Value> {
    let original = view(f, id)?["lumen_all_desktops"]["origin_workspace"]["name"].clone();
    request(f, &format!("workspace {original}"), None)?;
    save(
        &f.options
            .output
            .join("explicit-origin-desktop-navigation.json"),
        &json!({"tree":f.tree()?,"current":current_workspace(f)?,"target":view(f,id)?}),
    )?;
    require(
        current_workspace(f)?["name"] == original
            && view(f, id)?["lumen_all_desktops"]["projected"] == false,
        "Explicit origin desktop navigation kept the already focused view on another desktop",
    )?;
    Ok(original)
}

pub(super) fn back_and_forth(f: &mut Fixture, id: u64, original: &Value) -> Result<()> {
    request(f, "workspace_auto_back_and_forth yes", None)?;
    request(f, "workspace 2", None)?;
    request(f, &format!("workspace {original}"), None)?;
    save(
        &f.options
            .output
            .join("effective-desktop-auto-back-and-forth.json"),
        &json!({"tree":f.tree()?,"current":current_workspace(f)?,"target":view(f,id)?}),
    )?;
    require(
        current_workspace(f)?["name"] == *original,
        "Auto back-and-forth treated structural origin as the current effective desktop",
    )?;
    request(f, "workspace_auto_back_and_forth no", None)?;
    Ok(())
}

pub(super) fn enable(f: &mut Fixture, id: u64) -> Result<()> {
    for action in [
        "floating enable",
        "resize set 400 300",
        "move position 300 200",
    ] {
        request(f, &format!("[con_id={id}] {action}"), None)?;
    }
    request(f, "workspace 2", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    Ok(())
}

pub(super) fn move_window(
    f: &mut Fixture,
    id: u64,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
) -> Result<(Value, Value)> {
    let before = f.tree()?;
    let floating = view(f, id)?;
    let start = frame(&floating)?;
    gesture(
        f,
        DragInput {
            pointer,
            log,
            serial,
        },
        start,
        (start.0 + 70, start.1 + 45),
        false,
    )?;
    raw(f, "floating-same-output-move", &before)?;
    let moved = view(f, id)?;
    Ok((floating, moved))
}

pub(super) fn verify_move(f: &mut Fixture, id: u64, moved: &Value, floating: &Value) -> Result<()> {
    require(
        moved["lumen_all_desktops"]["origin_workspace"]
            == floating["lumen_all_desktops"]["origin_workspace"]
            && number(moved, "rect", "x")? == number(floating, "rect", "x")? + 70
            && number(moved, "rect", "y")? == number(floating, "rect", "y")? + 45
            && focused(f)? == id
            && current_workspace(f)?["name"] == "2",
        "Ordinary projected floating move rewrote origin or failed real geometry change",
    )?;
    Ok(())
}

pub(super) fn resize(
    f: &mut Fixture,
    id: u64,
    DragInput {
        pointer,
        log,
        serial,
    }: DragInput<'_>,
    moved: &Value,
) -> Result<Value> {
    let before = f.tree()?;
    let start = (
        number(moved, "rect", "x")? + number(moved, "rect", "width")? - 1,
        number(moved, "rect", "y")? + 100,
    );
    gesture(
        f,
        DragInput {
            pointer,
            log,
            serial,
        },
        start,
        (start.0 + 60, start.1),
        false,
    )?;
    raw(f, "floating-projection-resize", &before)?;
    let resized = view(f, id)?;
    Ok(resized)
}

pub(super) fn verify_resize(resized: &Value, moved: &Value) -> Result<()> {
    require(
        resized["lumen_all_desktops"]["origin_workspace"]
            == moved["lumen_all_desktops"]["origin_workspace"]
            && number(resized, "rect", "width")? == number(moved, "rect", "width")? + 60,
        "Direct projected floating resize was blocked or rewrote origin",
    )?;

    Ok(())
}
