use super::*;

fn dock_call(ctx: &Context, qml: &Path, action: &str, args: &[&str]) -> Result<String> {
    let name = path(qml);
    let mut command = vec!["-p", name.as_str(), "ipc", "call", "minimizedDock", action];
    command.extend_from_slice(args);
    ctx.call("quickshell", &command)
}
fn ui(ctx: &Context, qml: &Path) -> Result<Value> {
    Ok(serde_json::from_str(&dock_call(ctx, qml, "status", &[])?)?)
}
fn node(ctx: &Context, id: &Value) -> Result<Option<Value>> {
    ctx.find(id)
}
fn make(ctx: &mut Context, key: &str) -> Result<Value> {
    let qml = ctx.root.0.join(format!("minimized-{key}.qml"));
    fs::write(&qml, include_str!("../window_controls_client.qml"))?;
    ctx.vars
        .insert("WINDOW_CONTROLS_TITLE".into(), "Same document title".into());
    let index = ctx.launch(
        "quickshell",
        &["-p", &path(&qml)],
        &format!("minimized-{key}.log"),
        false,
    )?;
    let pid = ctx.children[index].0.id();
    wait(&format!("{key} native document"), || {
        Ok(find_node(&ctx.tree()?, |item| {
            item["pid"] == pid && item["name"] == "Same document title"
        }))
    })
}
fn length(ctx: &Context, qml: &Path, key: &str, amount: usize) -> Result<Value> {
    wait(&format!("{amount} {key}"), || {
        let row = ui(ctx, qml)?;
        Ok((row[key]
            .as_array()
            .is_some_and(|items| items.len() == amount))
        .then_some(row))
    })
}
fn other_key(rows: &Value, excluded: &str) -> Result<String> {
    rows["entries"]
        .as_array()
        .ok_or("No minimized entries")?
        .iter()
        .filter_map(|item| item["key"].as_str())
        .find(|key| *key != excluded)
        .map(str::to_owned)
        .ok_or_else(|| fail("No distinct minimized key"))
}
fn point(ctx: &mut Context, qml: &Path, key: &str) -> Result<()> {
    let row = ui(ctx, qml)?;
    let index = row["keys"]
        .as_array()
        .ok_or("No Dock keys")?
        .iter()
        .position(|item| item == key)
        .ok_or("Captured Dock item is absent")? as f64;
    let width = row["width"].as_f64().ok_or("Dock width missing")?;
    let slot = row["slot"].as_f64().ok_or("Dock slot missing")?;
    let shelf = row["shelf"].as_f64().ok_or("Dock shelf missing")?;
    let x = ((1280.0 - width) / 2.0 + 12.0 + (index + 0.5) * slot).round() as i64;
    let y = (900.0 - 7.0 - shelf / 2.0).round() as i64;
    ctx.checked(&format!("seat seat0 cursor set {x} {y}"))?;
    // A zero delta can be coalesced when returning to the same Dock item.
    ctx.pointer_command("m 1 0")?;
    wait("genuine minimized Dock hover", || {
        Ok((ui(ctx, qml)?["hovered"] == index as i64).then_some(()))
    })
}
fn minimized(ctx: &Context, id: &Value, wanted: bool) -> Result<Value> {
    wait("exact native minimized state", || {
        Ok(node(ctx, id)?.filter(|item| item["lumen_state"]["minimised"] == wanted))
    })
}
fn launch(ctx: &mut Context) -> Result<PathBuf> {
    ctx.checked("output HEADLESS-1 resolution 1280x900 position 0 0; output HEADLESS-2 resolution 1024x768 position \
        1280 0; focus output HEADLESS-1")?;
    ctx.pointer_start()?;
    ctx.pointer_command("m 0 0")?;
    ctx.launch("wtype", &["-s", "120000"], "keyboard.log", false)?;
    wait("virtual pointer capability", || {
        let seats = ctx.sway(&["-t", "get_seats"])?;
        Ok(seats
            .as_array()
            .and_then(|rows| {
                rows.iter().find(|seat| {
                    seat["capabilities"]
                        .as_i64()
                        .is_some_and(|value| value & 1 != 0)
                })
            })
            .cloned())
    })?;
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["dark"],
        "preferences":{"dockMagnification":false,"reduceMotion":true,"dockMinimizeDestination":"application"}}),
    )?;
    let qml = ctx.root.0.join("minimized-dock.qml");
    fs::write(&qml, include_str!("../minimized_dock.qml"))?;
    ctx.launch(
        "quickshell",
        &["-p", &path(&qml)],
        "minimized-dock.log",
        false,
    )?;
    wait("application Dock destination", || {
        Ok((ui(ctx, &qml)?["mode"] == "application").then_some(()))
    })?;
    Ok(qml)
}
mod restore;
mod retirement;
pub fn run(ctx: &mut Context) -> Result<()> {
    let qml = launch(ctx)?;
    let (ids, boxes) = restore::pair(ctx, &qml)?;
    let (key1, key2) = restore::cycle(ctx, &qml)?;
    restore::select(ctx, &qml, &key2)?;
    let key2 = restore::keyboard(ctx, &qml, &ids, &boxes, (&key1, key2))?;
    let key1 = restore::pointer(ctx, &qml, &ids, &boxes, (&key1, &key2))?;
    retirement::retire(ctx, &qml, &ids, key1)?;
    let id3 = retirement::replace(ctx, &qml, &ids)?;
    retirement::change(ctx, &qml, &ids, &id3, &key2)?;
    report(ctx, &qml, &ids, id3)
}
fn report(ctx: &Context, qml: &Path, ids: &[Value; 2], id3: Value) -> Result<()> {
    ctx.picture("application-destination.png")?;
    dock_call(ctx, qml, "mode", &["windows"])?;
    length(ctx, qml, "entries", 2)?;
    ctx.picture("window-destination.png")?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"nativeIds":[ids[0],ids[1],id3],
        "checks":["default application destination retains one item","same-title minimized handles remain distinct",
            "mode cycle and re-minimize retire stale leases","keyboard and pointer restore exact siblings",
            "retired held lease cannot activate replacement","destination change retires held item"]}),
    )?;
    Ok(())
}
