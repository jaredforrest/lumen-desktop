//! Physical Dock motion, tooltip, and persisted reorder acceptance.
use super::*;

fn state(ctx: &Context) -> Result<Value> {
    ctx.ui()
}
fn settings_request(ctx: &Context, method: &str, args: &[&str]) -> Result<Value> {
    let reply = ctx.ipc(method, args)?;
    fs::write(ctx.opt.output.join(format!("ipc-{method}.txt")), &reply)?;
    serde_json::from_str(&reply)
        .map_err(|error| fail(format!("Dock {method} returned {reply:?}: {error}")))
}
fn pin_argument(pins: &[impl AsRef<str>]) -> Result<String> {
    need(
        pins.iter().all(|pin| {
            !pin.as_ref().is_empty()
                && pin
                    .as_ref()
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
        }),
        "Synthetic pin identifiers must fit the bounded IPC alphabet",
    )?;
    Ok(pins.iter().map(AsRef::as_ref).collect::<Vec<_>>().join("|"))
}
fn keys(row: &Value) -> Result<Vec<String>> {
    Ok(row["keys"]
        .as_array()
        .ok_or("Missing Dock keys")?
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_owned())
        .collect())
}
fn index(row: &Value, key: &str) -> Result<usize> {
    keys(row)?
        .iter()
        .position(|item| item == key)
        .ok_or_else(|| fail(format!("Missing Dock key {key}")))
}
fn center(ctx: &Context, key: &str) -> Result<(f64, f64)> {
    let row = state(ctx)?;
    let i = index(&row, key)? as f64;
    Ok((
        (1280.0 - row["width"].as_f64().ok_or("Dock width")?) / 2.0
            + 12.0
            + (i + 0.5) * row["slot"].as_f64().ok_or("Dock slot")?,
        900.0 - 7.0 - row["shelf"].as_f64().ok_or("Dock shelf")? / 2.0,
    ))
}
fn settled(row: &Value) -> bool {
    row["tiles"].as_array().is_some_and(|tiles| {
        tiles.iter().all(|tile| {
            let (Some(width), Some(base), Some(mag)) = (
                tile["width"].as_f64(),
                tile["base"].as_f64(),
                tile["magnification"].as_f64(),
            ) else {
                return false;
            };
            (width - base - 18.0 * mag).abs() < 0.15
        })
    })
}
fn writes(ctx: &Context) -> Result<Vec<Value>> {
    let file = ctx.opt.output.join("writes.jsonl");
    if !file.exists() {
        return Ok(vec![]);
    }
    fs::read_to_string(file)?
        .lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}
fn point(ctx: &mut Context, key: &str) -> Result<Value> {
    let location = center(ctx, key)?;
    ctx.move_pointer(location)?;
    wait("Dock hover", || {
        let row = state(ctx)?;
        Ok(
            (row["hovered"].as_i64() == Some(index(&row, key)? as i64) && row["contains"] == true)
                .then_some(row),
        )
    })
}
fn drag(ctx: &mut Context, source: &str, target: &str) -> Result<()> {
    point(ctx, source)?;
    ctx.press()?;
    wait("Dock held pointer", || {
        Ok((state(ctx)?["pressed"] == true).then_some(()))
    })?;
    held_poll(ctx, source)?;
    let location = center(ctx, target)?;
    ctx.move_pointer(location)?;
    wait("Dock drag target", || {
        let row = state(ctx)?;
        Ok((row["dragging"] == true
            && row["hovered"].as_i64() == Some(index(&row, target)? as i64))
        .then_some(()))
    })?;
    Ok(())
}
fn pins(row: &Value) -> Result<Vec<String>> {
    Ok(row["pins"]
        .as_array()
        .ok_or("Missing pins")?
        .iter()
        .map(|v| v.as_str().unwrap_or("").into())
        .collect())
}
fn move_continuous(ctx: &mut Context, location: (f64, f64), delay_ms: u64) -> Result<()> {
    let steps = (((location.0 - ctx.position.0).abs() / 8.0).floor() as usize).max(1);
    let dx = (location.0 - ctx.position.0) / steps as f64;
    let dy = (location.1 - ctx.position.1) / steps as f64;
    for _ in 0..steps {
        ctx.write(
            ctx.pointer.ok_or("Pointer missing")?,
            &format!("m {dx:.5} {dy:.5}\n"),
        )?;
        ctx.position.0 += dx;
        ctx.position.1 += dy;
        pause(delay_ms);
    }
    Ok(())
}
mod capture;
mod keyboard;
mod reorder;
mod setup;
mod sweep;
pub fn run(ctx: &mut Context) -> Result<()> {
    setup::prepare(ctx)?;
    setup::instrument(ctx)?;
    let qml = path(&ctx.qml);
    let shell = ctx.launch("quickshell", &["-p", &qml], "shell.log", false)?;
    let initial = setup::ready(ctx)?;
    let all = keys(&initial)?;
    let sweeps = sweep::sweep(ctx, &all)?;
    let mut checks = vec![
        "Three continuous sweeps vary motion rate, neighbour tooltips and endpoint magnification, then clear without \
            actions",
    ];
    let original_pins = pins(&initial)?;
    capture::cancel(ctx, &initial, &mut checks)?;
    keyboard::keyboard(ctx, &all, &mut checks)?;
    capture::held_edit(ctx, &original_pins, &mut checks)?;
    reorder::persist(ctx, shell, &qml, &mut checks)?;
    setup::check_logs(ctx)?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks,"sweeps":sweeps,"writes":writes(ctx)?,
        "final":state(ctx)?,"settingsScope":
            "Synthetic private settings transport with production Dock, SettingsState and model",
        "liveSocketUnchanged":env::var("SWAYSOCK").ok()==ctx.original_socket}),
    )?;
    println!("PASS physical Dock motion and persisted reorder");
    Ok(())
}
fn held_poll(ctx: &Context, source: &str) -> Result<()> {
    settings_request(ctx, "pollSettings", &[])?;
    wait("Actual held read running", || {
        let row = state(ctx)?;
        Ok((row["busy"] == true && row["applying"] == false).then_some(row))
    })?;
    wait("Dock held refresh complete", || {
        let row = state(ctx)?;
        Ok((row["busy"] == false).then_some(row))
    })?;
    let held = state(ctx)?;
    need(
        held["pressed"] == true && held["pressedKey"] == source && held["intentValid"] == true,
        "A read-only poll invalidated the physically captured Dock press",
    )?;
    Ok(())
}
