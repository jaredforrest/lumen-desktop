use super::*;
fn protocol_count(log: &str, kind: &str, event: &str) -> usize {
    log.lines()
        .filter(|line| {
            line.contains(&format!("wl_{kind}#")) && line.contains(&format!(".{event}("))
        })
        .count()
}
fn input_absent(ctx: &Context, kind: &str) -> Result<Option<()>> {
    let rows = ctx.sway(&["-t", "get_inputs"])?;
    Ok(rows
        .as_array()
        .is_some_and(|rows| rows.iter().all(|row| row["type"] != kind))
        .then_some(()))
}

fn reconnect_keyboard(
    ctx: &Context,
    keyboard: Keyboard,
    cases: &mut Vec<Value>,
) -> Result<(Keyboard, PathBuf)> {
    ctx.ipc("returnCase", &["reconnect"])?;
    wait("reconnect window", || active(ctx))?;
    ctx.ipc("focus", &["Default input"])?;
    focused(ctx, "Default input")?;
    let log_path = ctx.opt.output.join("shared-control-shell.log");
    let before = protocol_count(&fs::read_to_string(&log_path)?, "keyboard", "enter");
    drop(keyboard);
    wait("keyboard capability absent", || {
        input_absent(ctx, "keyboard")
    })?;
    let mut keyboard = Keyboard::start(ctx, "shared-control-keyboard-reconnected.log")?;
    wait("keyboard re-enter", || {
        let log = fs::read_to_string(&log_path)?;
        Ok(
            (protocol_count(&log, "keyboard", "enter") > before && state(ctx)?["active"] == true)
                .then_some(()),
        )
    })?;
    keyboard.text("reconnected")?;
    wait("reconnected keyboard text", || {
        Ok((state(ctx)?["input"] == "reconnected").then_some(()))
    })?;
    cases.push(json!({"kind":"KeyboardReconnect","state":state(ctx)?}));
    Ok((keyboard, log_path))
}
fn move_to_input(ctx: &mut Context, pid: u32) -> Result<()> {
    let node = find_node(&ctx.tree()?, |row| {
        row["pid"] == pid && row["name"] == "Return eligibility"
    })
    .ok_or("Return eligibility node missing")?;
    let row = state(ctx)?;
    let rect = &row["target"];
    let x = number(&node["rect"]["x"])? as f64
        + number(&node["window_rect"]["x"])? as f64
        + rect["x"].as_f64().ok_or("Return x")?
        + rect["width"].as_f64().ok_or("Return width")? / 2.0;
    let y = number(&node["rect"]["y"])? as f64
        + number(&node["window_rect"]["y"])? as f64
        + rect["y"].as_f64().ok_or("Return y")?
        + rect["height"].as_f64().ok_or("Return height")? / 2.0;
    ctx.move_pointer((x, y))?;
    Ok(())
}
fn reconnect_pointer(ctx: &mut Context, pid: u32, log_path: &Path) -> Result<()> {
    let before = protocol_count(&fs::read_to_string(&log_path)?, "pointer", "enter");
    let pointer = ctx.pointer.take().ok_or("Pointer missing")?;
    ctx.children[pointer].stop(libc::SIGTERM)?;
    wait("pointer capability absent", || input_absent(ctx, "pointer"))?;
    ctx.pointer_start()?;
    move_to_input(ctx, pid)?;
    wait("pointer re-enter", || {
        let log = fs::read_to_string(&log_path)?;
        Ok(
            (protocol_count(&log, "pointer", "enter") > before && state(ctx)?["active"] == true)
                .then_some(()),
        )
    })?;
    Ok(())
}
fn check_log(log_path: &Path) -> Result<String> {
    let log = fs::read_to_string(&log_path)?;
    need(
        log.len() <= 8 * 1024 * 1024,
        "Protocol trace exceeded 8 MiB",
    )?;
    need(
        !["ReferenceError", "TypeError", "binding loop"]
            .iter()
            .any(|s| log.contains(s)),
        "Shared control QML diagnostic",
    )?;
    need(
        protocol_count(&log, "keyboard", "enter") > 0
            && protocol_count(&log, "keyboard", "leave") > 0
            && protocol_count(&log, "pointer", "enter") > 0
            && protocol_count(&log, "pointer", "leave") > 0,
        "Missing protocol enter/leave",
    )?;
    Ok(log)
}
pub(super) fn finish(
    ctx: &mut Context,
    pid: u32,
    keyboard: Keyboard,
    mut cases: Vec<Value>,
) -> Result<()> {
    let (mut keyboard, log_path) = reconnect_keyboard(ctx, keyboard, &mut cases)?;
    reconnect_pointer(ctx, pid, &log_path)?;
    verify_press(ctx, &mut keyboard, &mut cases)?;
    ctx.ipc("open", &["Brightness"])?;
    wait("last window", || active(ctx))?;
    keyboard.key("Escape")?;
    wait("last dismissal", || {
        Ok((state(ctx)?["visible"] == false).then_some(()))
    })?;
    let log = check_log(&log_path)?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"cases":cases,"protocolTraceBytes":log.len(),
        "scope":"Actual shared control input and constrained editor cancellation; private provider and input devices"}),
    )?;
    println!(
        "PASS shared control native typography: {} cases",
        cases.len()
    );
    Ok(())
}
fn verify_press(ctx: &mut Context, keyboard: &mut Keyboard, cases: &mut Vec<Value>) -> Result<()> {
    ctx.press()?;
    ctx.release()?;
    wait("pointer field press", || {
        Ok((state(ctx)?["returnPointerPresses"] == 1).then_some(()))
    })?;
    keyboard.text(" pointer")?;
    wait("pointer preserves focus", || {
        Ok((state(ctx)?["input"] == "reconnected pointer").then_some(()))
    })?;
    need(
        state(ctx)?["returnActions"] == json!([]),
        "Pointer reconnect triggered action",
    )?;
    cases.push(json!({"kind":"PointerReconnect","state":state(ctx)?}));
    Ok(())
}
