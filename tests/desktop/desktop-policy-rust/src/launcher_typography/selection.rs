use super::*;
pub(super) fn list(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    mode: &str,
    small: bool,
) -> Result<Value> {
    // Keep the previous preview pointer out of newly mapped hover-select rows.
    ctx.move_pointer((1., 1.))?;
    open(ctx, "launcher")?;
    ctx.ipc("layout", &["list"])?;
    type_query(ctx, keyboard, "application", 2)?;
    keyboard.key("Down")?;
    ready(
        ctx,
        |r| r["launcher"]["selected"] == 1,
        "launcher list selection",
    )?;
    let list_paint = painted(ctx, &format!("{mode}-{small}-list"), false)?;
    keyboard.key("Return")?;
    action(ctx, json!(["fixture.second"]))?;
    Ok(json!({"mode":mode,"small":small,"case":"list-selection-return","paint":list_paint}))
}
pub(super) fn preview(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    mode: &str,
    small: bool,
) -> Result<Value> {
    open(ctx, "launcher")?;
    ctx.ipc("layout", &["preview"])?;
    type_query(ctx, keyboard, "application", 2)?;
    focus(ctx, "Search result preview")?;
    keyboard.key("End")?;
    if small {
        ready(
            ctx,
            |r| r["control"]["contentY"].as_f64().unwrap_or(0.) > 0.,
            "preview scroll",
        )?;
    }
    keyboard.key("Tab")?;
    ready(
        ctx,
        |r| {
            r["focus"].as_array().is_some_and(|items| {
                items
                    .iter()
                    .any(|v| v.as_str().is_some_and(|s| s.contains("Open")))
            })
        },
        "preview Open focus",
    )?;
    focus(ctx, "Open")?;
    let preview_paint = painted(ctx, &format!("{mode}-{small}-preview"), false)?;
    keyboard.key("space")?;
    action(ctx, json!(["fixture.first"]))?;
    Ok(json!({"mode":mode,"small":small,"case":"preview-space","paint":preview_paint}))
}
pub(super) fn changed(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    mode: &str,
    small: bool,
) -> Result<Value> {
    open(ctx, "launcher")?;
    ctx.ipc("layout", &["preview"])?;
    type_query(ctx, keyboard, "application", 2)?;
    focus(ctx, "Open")?;
    let before = state(ctx)?["currentKey"].clone();
    ctx.ipc("select", &["1"])?;
    ready(
        ctx,
        |r| r["currentKey"] != before,
        "changed launcher selection",
    )?;
    keyboard.key("Return")?;
    no_action(ctx, keyboard)?;
    Ok(json!({"mode":mode,"small":small,"case":"changed-selection-refuses-return"}))
}
pub(super) fn removed(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    mode: &str,
    small: bool,
) -> Result<Value> {
    open(ctx, "launcher")?;
    ctx.ipc("layout", &["preview"])?;
    type_query(ctx, keyboard, "application", 2)?;
    focus(ctx, "Open")?;
    let before = state(ctx)?["currentKey"].clone();
    ctx.ipc("removeSelected", &[])?;
    ready(
        ctx,
        |r| r["currentKey"] != before,
        "removed launcher result",
    )?;
    keyboard.key("space")?;
    no_action(ctx, keyboard)?;
    Ok(json!({"mode":mode,"small":small,"case":"removed-result-refuses-space"}))
}
pub(super) fn click(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    mode: &str,
    small: bool,
) -> Result<Value> {
    open(ctx, "launcher")?;
    ctx.ipc("layout", &["preview"])?;
    type_query(ctx, keyboard, "application", 2)?;
    let row = focus(ctx, "Open")?;
    ctx.move_pointer(target_point(&row)?)?;
    ctx.press()?;
    ctx.release()?;
    action(ctx, json!(["fixture.first"]))?;
    Ok(json!({"mode":mode,"small":small,"case":"preview-pointer-click"}))
}
pub(super) fn retarget(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    mode: &str,
    small: bool,
) -> Result<Value> {
    open(ctx, "launcher")?;
    ctx.ipc("layout", &["preview"])?;
    type_query(ctx, keyboard, "application", 2)?;
    let row = focus(ctx, "Open")?;
    let before = row["currentKey"].clone();
    ctx.move_pointer(target_point(&row)?)?;
    ctx.press()?;
    ready(
        ctx,
        |r| r["control"]["pressed"] == true,
        "held preview action",
    )?;
    ctx.ipc("select", &["1"])?;
    ready(ctx, |r| r["currentKey"] != before, "held preview retarget")?;
    ctx.release()?;
    ready(
        ctx,
        |r| r["control"]["pressed"] == false,
        "preview pointer release",
    )?;
    no_action(ctx, keyboard)?;
    Ok(json!({"mode":mode,"small":small,"case":"changed-selection-refuses-pointer-release"}))
}
pub(super) fn show_folder(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    mode: &str,
    small: bool,
) -> Result<Value> {
    open(ctx, "launcher")?;
    ctx.ipc("openFiles", &[])?;
    type_query(ctx, keyboard, "private", 1)?;
    focus(ctx, "Open")?;
    keyboard.key("Tab")?;
    focus(ctx, "Show Folder")?;
    let show_paint = painted(ctx, &format!("{mode}-{small}-show-folder"), false)?;
    keyboard.key("Return")?;
    action(
        ctx,
        json!([{"path":"/home/fixture/document.txt","parent":true,"token":"private-token","browse":true}]),
    )?;
    Ok(json!({"mode":mode,"small":small,"case":"captured-file-show-folder","paint":show_paint}))
}

pub(super) fn attach_pointer(ctx: &mut Context) -> Result<()> {
    ctx.pointer_start()?;
    // The first motion registers the device, so send it before positioning the wheel.
    ctx.pointer_command("m 0 0")?;
    wait("launcher virtual pointer", || {
        let seats = ctx.sway(&["-t", "get_seats"])?;
        Ok(seats
            .as_array()
            .is_some_and(|rows| {
                rows.iter().any(|seat| {
                    seat["capabilities"]
                        .as_i64()
                        .is_some_and(|bits| bits & 1 != 0)
                })
            })
            .then_some(()))
    })?;
    Ok(())
}
