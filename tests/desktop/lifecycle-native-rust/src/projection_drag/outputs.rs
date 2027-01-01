use super::*;

pub(super) fn configure(f: &mut Fixture, id: u64) -> Result<()> {
    request(f, &format!("[con_id={id}] lumen_window restore"), None)?;
    request(f, &format!("[con_id={id}] move position 300 200"), None)?;
    request(f, "workspace 2", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    request(f, "output HEADLESS-1 position 0 0", None)?;
    request(f, "create_output", None)?;
    request(f, "output HEADLESS-2 position 1440 0", None)?;
    Ok(())
}

pub(super) fn cross(
    f: &mut Fixture,
    id: u64,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
) -> Result<Value> {
    let before = f.tree()?;
    let old = view(f, id)?;
    let start = frame(&old)?;
    gesture(
        f,
        DragInput {
            pointer,
            log,
            serial,
        },
        start,
        (1700, 300),
        false,
    )?;
    raw(f, "explicit-cross-output-pointer-move", &before)?;
    let cross = view(f, id)?;
    require(
        cross["lumen_all_desktops"]["origin_output"]["name"] == "HEADLESS-2"
            && cross["lumen_all_desktops"]["revision"] != old["lumen_all_desktops"]["revision"]
            && focused(f)? == id
            && cross["visible"] == true,
        "Explicit cross-output pointer move failed owning-output/revision transition",
    )?;
    Ok(old)
}

pub(super) fn reject_old(f: &mut Fixture, old: &Value) -> Result<()> {
    let before = f.tree()?;
    request(
        f,
        &operation(old, false)?,
        Some("Projection witness unavailable"),
    )?;
    raw(f, "cross-output-old-witness-refusal", &before)?;
    require(
        before == f.tree()?,
        "Old pointer origin witness mutated current view",
    )?;

    Ok(())
}

pub(super) fn ancestor(f: &mut Fixture, id: u64, original: &Value) -> Result<u64> {
    request(f, &format!("workspace {original}"), None)?;
    request(
        f,
        &format!("[con_id={id}] move container to workspace {original}"),
        None,
    )?;
    request(f, &format!("[con_id={id}] floating disable"), None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    request(f, "split v", None)?;
    let ancestor = nodes(f)?
        .into_iter()
        .find(|n| {
            n["type"] == "con"
                && n["pid"].is_null()
                && n["nodes"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|n| n["id"] == id))
        })
        .ok_or("Actual nonview ancestor missing")?;
    let ancestor_id = ancestor["id"].as_u64().ok_or("Ancestor id")?;
    Ok(ancestor_id)
}

pub(super) fn project(f: &mut Fixture, id: u64, ancestor_id: u64) -> Result<()> {
    request(f, &format!("[con_id={ancestor_id}] floating enable"), None)?;
    request(f, "workspace 2", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    require(
        view(f, id)?["lumen_all_desktops"]["projected"] == true,
        "Ancestor fixture requires real projected leaf",
    )?;
    Ok(())
}

pub(super) fn move_ancestor(
    f: &mut Fixture,
    id: u64,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
) -> Result<(Value, Value)> {
    let before = f.tree()?;
    let layout = structural(&origin(f, id)?);
    let node = view(f, id)?;
    let start = frame(&node)?;
    gesture(
        f,
        DragInput {
            pointer,
            log,
            serial,
        },
        start,
        (start.0 + 80, start.1 + 50),
        false,
    )?;
    raw(f, "nonview-floating-ancestor-move", &before)?;
    Ok((layout, node))
}

pub(super) fn verify_move(f: &mut Fixture, id: u64, layout: &Value) -> Result<()> {
    require(
        *layout == structural(&origin(f, id)?)
            && focused(f)? == id
            && current_workspace(f)?["name"] == "2",
        "Ambiguous nonview ancestor pointer move changed projected structural owner",
    )?;
    Ok(())
}

pub(super) fn resize_ancestor(
    f: &mut Fixture,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
    node: &Value,
) -> Result<()> {
    let before = f.tree()?;
    let start = (
        number(node, "rect", "x")? + number(node, "rect", "width")? - 1,
        number(node, "rect", "y")? + 100,
    );
    gesture(
        f,
        DragInput {
            pointer,
            log,
            serial,
        },
        start,
        (start.0 + 80, start.1),
        false,
    )?;
    raw(f, "nonview-floating-ancestor-resize", &before)?;
    Ok(())
}

pub(super) fn verify_resize(f: &mut Fixture, id: u64, layout: &Value) -> Result<()> {
    require(
        *layout == structural(&origin(f, id)?)
            && focused(f)? == id
            && current_workspace(f)?["name"] == "2",
        "Ambiguous nonview ancestor pointer resize changed projected structural owner",
    )?;
    Ok(())
}

pub(super) fn floating_ancestor(
    f: &mut Fixture,
    id: u64,
    DragInput {
        pointer,
        log,
        serial,
    }: DragInput<'_>,
    original: &Value,
) -> Result<()> {
    let ancestor_id = ancestor(f, id, original)?;

    project(f, id, ancestor_id)?;

    let (layout, node) = move_ancestor(f, id, pointer, log, serial)?;

    verify_move(f, id, &layout)?;

    resize_ancestor(f, pointer, log, serial, &node)?;

    verify_resize(f, id, &layout)?;

    Ok(())
}
