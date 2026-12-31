use super::*;
pub fn setup(opt: Options) -> Result<Context> {
    fs::create_dir(&opt.output)?;
    let (root, runtime, vars) = setup::environment(&opt)?;
    let swaymsg = opt
        .sway
        .parent()
        .ok_or("Compositor bin directory missing")?
        .join("swaymsg");
    let qml = root.0.join("unused.qml");
    let mut ctx = Context {
        opt,
        root,
        vars,
        swaymsg,
        qml,
        procs: Vec::new(),
        captured: Vec::new(),
        shell_pid: 0,
        pointer: None,
        held: false,
        position: (0., 0.),
    };
    setup::private_bus(&runtime, &mut ctx)?;
    setup::compositor(&runtime, &mut ctx)?;
    Ok(ctx)
}
use support::{act, group, group_hidden, independent_state, keyboard_recipient, placement, state};
pub fn run(ctx: &mut Context) -> Result<()> {
    let client_index = prepare(ctx)?;
    let mut checks = vec!["Native parent follows owner; independent roots receive distinct groups"];
    let before = exercise_selection(ctx, client_index)?;
    checks.push("Atomic add/remove/select, stale revision/PID rejection; real keyboard recipients and hidden-window \
        pointer exclusion");
    exercise_disable(ctx, &before)?;
    checks.push("Disabled mode preserves ordinary geometry and independent minimized/application-hidden reasons");
    disable::show_desktop(ctx)?;
    checks.push(
        "Show Desktop suspension and disable/restore retain all exact live document identities",
    );
    exercise_sticky(ctx)?;
    checks.push("Sticky windows stay outside grouping; removing sticky status creates a fresh ordinary group");
    exercise_suspension(ctx)?;
    checks.push("Actual fullscreen/pair contexts suspend grouping; actual session lock rejects mutations until unlock");
    exercise_retirement(ctx, client_index)?;
    checks.push("Incoming mapped window receives selected independent group; actual process exit removes membership");
    checks.push("Native workspace movement and destruction reconcile exact membership");
    retire::shutdown(ctx)?;
    ctx.result(&checks)?;
    println!("PASS native window groups");
    Ok(())
}
mod changes;
mod disable;
mod retire;
mod selection;
mod setup;

fn prepare(ctx: &mut Context) -> Result<usize> {
    let client_index = selection::launch(ctx)?;

    selection::enable(ctx)?;

    Ok(client_index)
}

fn exercise_selection(ctx: &mut Context, client_index: usize) -> Result<Vec<Value>> {
    let g = selection::stale(ctx)?;

    selection::reject_wrong_pid(ctx, &g)?;

    selection::focus(ctx)?;

    let before = selection::press(ctx)?;

    selection::second(ctx)?;

    selection::modal(ctx, client_index)?;

    Ok(before)
}

fn exercise_disable(ctx: &mut Context, before: &[Value]) -> Result<()> {
    disable::minimize(ctx)?;

    let hidden = disable::hide(ctx)?;

    let off = disable::disable(ctx)?;

    disable::verify_hidden(ctx, before, &hidden, &off)?;

    disable::restore(ctx)?;

    Ok(())
}

fn exercise_sticky(ctx: &mut Context) -> Result<()> {
    changes::sticky(ctx)?;

    changes::unstick(ctx)?;

    Ok(())
}

fn exercise_suspension(ctx: &mut Context) -> Result<()> {
    changes::fullscreen(ctx)?;

    changes::paired(ctx)?;

    let lock_index = changes::lock(ctx)?;

    changes::unlock(ctx, lock_index)?;

    Ok(())
}

fn exercise_retirement(ctx: &mut Context, client_index: usize) -> Result<()> {
    retire::workspace(ctx)?;

    retire::disconnect(ctx)?;

    retire::close(ctx, client_index)?;

    let (incoming, new_window) = retire::launch(ctx)?;

    retire::selected(ctx, &new_window)?;

    retire::exit(ctx, incoming, &new_window)?;

    Ok(())
}
mod support;
