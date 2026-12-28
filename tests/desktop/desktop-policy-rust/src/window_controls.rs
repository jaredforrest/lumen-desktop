use super::*;

fn native(ctx: &Context, id: &Value) -> Result<Option<Value>> {
    ctx.find(id)
}
fn named(ctx: &Context, title: &str) -> Result<Option<Value>> {
    Ok(find_node(&ctx.tree()?, |node| {
        node["name"] == title && node["rect"]["width"].as_i64().unwrap_or(0) > 0
    }))
}
fn settled(ctx: &Context, id: &Value) -> Result<Value> {
    wait("settled native title frame", || {
        let node = native(ctx, id)?;
        Ok(node.filter(|node| {
            node["deco_rect"]["height"].as_i64().unwrap_or(0) >= 32
                && node["rect"]["width"].as_i64().unwrap_or(0) > 100
        }))
    })
}
fn click(ctx: &mut Context, id: &Value, index: i64) -> Result<()> {
    ctx.checked(&format!("[con_id={id}] focus"))?;
    wait("focused native control owner", || {
        Ok(native(ctx, id)?.filter(|node| node["focused"] == true))
    })?;
    let node = settled(ctx, id)?;
    let x = number(&node["rect"]["x"])? + 20 + index * 20;
    let y = number(&node["rect"]["y"])? - number(&node["deco_rect"]["height"])? + 16;
    ctx.checked(&format!("seat seat0 cursor set {x} {y}"))?;
    ctx.pointer_command("m 0 0")?;
    ctx.press()?;
    ctx.release()
}
fn rejected(ctx: &Context, id: &Value, action: &str) -> Result<()> {
    let result = Command::new(&ctx.swaymsg)
        .args(["-r", &format!("[con_id={id}] lumen_window {action}")])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    let reply: Value = serde_json::from_slice(&result.stdout)?;
    need(
        result.status.code() == Some(2)
            && reply.as_array().is_some_and(|rows| {
                !rows.is_empty() && rows.iter().all(|row| row["success"] == false)
            }),
        format!("Unavailable {action} unexpectedly accepted: {reply}"),
    )
}
fn open(ctx: &mut Context, title: &str) -> Result<(usize, Value)> {
    let qml = ctx.root.0.join(format!("{}.qml", title.replace(' ', "-")));
    fs::write(&qml, include_str!("../window_controls_client.qml"))?;
    ctx.vars
        .insert("WINDOW_CONTROLS_TITLE".into(), title.into());
    let index = ctx.launch(
        "quickshell",
        &["-p", &path(&qml)],
        &format!("{}.log", title.replace(' ', "-")),
        false,
    )?;
    let node = wait(&format!("{title} native client"), || named(ctx, title))?;
    Ok((index, node))
}
fn dock_state(ctx: &Context, qml: &Path) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.call(
        "quickshell",
        &["-p", &path(qml), "ipc", "call", "windowContracts", "status"],
    )?)?)
}
fn dock_open(ctx: &Context, qml: &Path) -> Result<()> {
    ctx.call(
        "quickshell",
        &["-p", &path(qml), "ipc", "call", "windowContracts", "open"],
    )?;
    Ok(())
}
mod constraints;
fn setup(ctx: &mut Context) -> Result<()> {
    ctx.checked(
        "output HEADLESS-2 disable; output HEADLESS-1 resolution 1280x900; focus output HEADLESS-1",
    )?;
    ctx.checked("default_floating_border normal 1; for_window [all] border normal 1")?;
    ctx.pointer_start()?;
    ctx.pointer_command("m 0 0")?;
    ctx.launch("wtype", &["-s", "120000"], "keyboard.log", false)?;
    wait("virtual seat pointer capability", || {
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
    Ok(())
}
mod documents;
use documents::*;
pub fn run(ctx: &mut Context) -> Result<()> {
    setup(ctx)?;
    constraints::fixed(ctx)?;
    constraints::utility(ctx)?;
    let (ids, before) = documents(ctx)?;
    let dock_qml = launch_dock(ctx)?;
    restore(ctx, &dock_qml, &ids, &before)?;
    ctx.picture("restored-documents.png")?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":[
        "fixed-size disabled controls and eleven commands refuse without mutation",
        "fixed-size minimize and restore remain available",
        "utility unsupported controls refuse and Close works",
        "two independent minimized documents restore through production Dock rows with exact geometry and focus"]}),
    )?;
    Ok(())
}
