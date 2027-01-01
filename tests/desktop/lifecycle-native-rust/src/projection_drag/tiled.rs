use super::*;

pub(super) fn launch(f: &mut Fixture, id: u64) -> Result<(std::path::PathBuf, usize, Value)> {
    let driver = lock::pinned(f, "wlrctl")?;
    let log = f.options.output.join("projection-drag-pointer.log");
    let pointer = f.launch_input_args(
        &driver,
        &["pointer", "move", "0", "0"],
        "projection-drag-pointer.log",
    )?;
    lock::pointer(f, pointer, &log, 1, "m 0 0\n")?;
    request(f, "seat seat0 cursor set 0 0", None)?;
    let node = view(f, id)?;
    Ok((log, pointer, node))
}

pub(super) fn press_green(
    f: &mut Fixture,
    pointer: usize,
    log: &std::path::Path,
    node: &Value,
) -> Result<()> {
    f.call(
        "grim",
        &[f.options
            .output
            .join("projected-gesture-frame.png")
            .to_str()
            .ok_or("Frame screenshot")?],
    )?;
    // Pinned IPC excludes decoration from rect.y/height; the native scene frame
    // starts one decoration height above this reported content rectangle.
    let green_x = number(node, "rect", "x")? + 60;
    let green_y = number(node, "rect", "y")? - number(node, "deco_rect", "height")? / 2;
    lock::pointer(
        f,
        pointer,
        log,
        2,
        &format!("m {green_x} {green_y}\np\nr\n"),
    )?;
    Ok(())
}

pub(super) fn verify_fullscreen(f: &mut Fixture, id: u64, node: &Value) -> Result<()> {
    wait_true(
        "physical projected green button activates usable fullscreen origin",
        || {
            save(
                &f.options.output.join("physical-green-fullscreen.json"),
                &json!({"before":node,"after":f.tree()?,"current":current_workspace(f)?}),
            )?;
            Ok(view(f, id)?["fullscreen_mode"] == 1
                && current_workspace(f)?["name"]
                    == node["lumen_all_desktops"]["origin_workspace"]["name"])
        },
    )?;
    Ok(())
}

pub(super) fn prepare_drag(f: &mut Fixture, id: u64) -> Result<(i64, i64, Value, Value)> {
    request(f, &format!("[con_id={id}] fullscreen disable"), None)?;
    request(f, "workspace 2", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    request(f, "seat seat0 cursor set 0 0", None)?;
    let node = view(f, id)?;
    let x = number(&node, "rect", "x")? + number(&node, "rect", "width")? / 2;
    let y = number(&node, "rect", "y")? - number(&node, "deco_rect", "height")? / 2;
    let before = f.tree()?;
    let layout = structural(&origin(f, id)?);
    Ok((x, y, before, layout))
}

pub(super) fn drag(
    f: &mut Fixture,
    pointer: usize,
    log: &std::path::Path,
    x: i64,
    y: i64,
) -> Result<()> {
    lock::pointer(f, pointer, log, 3, &format!("m {x} {y}\np\n"))?;
    // The first motion crosses Sway's drag threshold; a subsequent actual
    // motion updates the drop target in the newly entered seat operation.
    lock::pointer(f, pointer, log, 4, "m 30 20\n")?;
    lock::pointer(
        f,
        pointer,
        log,
        5,
        &format!("m {} {}\n", 1100 - x - 30, 700 - y - 20),
    )?;
    lock::pointer(f, pointer, log, 6, "r\n")?;
    Ok(())
}

pub(super) fn record(
    f: &mut Fixture,
    id: u64,
    before: &Value,
    layout: &Value,
    log: &std::path::Path,
) -> Result<()> {
    let after = f.tree()?;
    save(
        &f.options
            .output
            .join("tiled-projection-physical-drag-raw.json"),
        &json!({"before":before,"after":after,"targetId":id,"pointerLog":fs::read_to_string(log)?}),
    )?;
    save(
        &f.options.output.join("tiled-projection-physical-drag.json"),
        &json!({"before":before,"after":after,"originBefore":layout,"originAfter":structural(&origin(f,id)?),
                "target":view(f,id)?,"current":current_workspace(f)?,"focus":focused(f)?,
                "pointerLog":fs::read_to_string(log)?}),
    )?;
    Ok(())
}

pub(super) fn check_layout(f: &mut Fixture, id: u64, layout: &Value) -> Result<()> {
    require(
        *layout == structural(&origin(f, id)?)
            && current_workspace(f)?["name"] == "2"
            && focused(f)? == id,
        "Off-origin tiled pointer drag changed structural layout or active presentation",
    )?;
    Ok(())
}

pub(super) fn resize(
    f: &mut Fixture,
    id: u64,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
) -> Result<Value> {
    let node = view(f, id)?;
    let start = (
        number(&node, "rect", "x")? + number(&node, "rect", "width")? - 1,
        number(&node, "rect", "y")? + 120,
    );
    let before = f.tree()?;
    let tiled = structural(&origin(f, id)?);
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
    raw(f, "tiled-border-resize", &before)?;
    Ok(tiled)
}

pub(super) fn verify_resize(f: &mut Fixture, id: u64, tiled: Value) -> Result<()> {
    require(
        tiled == structural(&origin(f, id)?)
            && focused(f)? == id
            && current_workspace(f)?["name"] == "2",
        "Off-origin tiled border resize changed retained layout",
    )?;

    Ok(())
}
