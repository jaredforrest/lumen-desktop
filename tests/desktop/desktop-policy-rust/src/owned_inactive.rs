use super::*;

fn ipc(ctx: &Context, kind: &str, method: &str, args: &[&str]) -> Result<String> {
    let qml = ctx.root.0.join(format!("{kind}.qml"));
    let name = path(&qml);
    let mut command = vec!["-p", name.as_str(), "ipc", "call", "ownedInactive", method];
    command.extend_from_slice(args);
    ctx.call("quickshell", &command)
}
fn state(ctx: &Context, kind: &str, utility: bool) -> Result<Value> {
    let result: Value = serde_json::from_str(&ipc(
        ctx,
        kind,
        "state",
        &[if utility { "true" } else { "false" }],
    )?)?;
    Ok(result)
}
fn exact_node(ctx: &Context, kind: &str, utility: bool, pid: u32) -> Result<Option<Value>> {
    let title = state(ctx, kind, utility)?["title"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    Ok(find_node(&ctx.tree()?, |node| {
        node["pid"] == pid && node["name"] == title
    }))
}
fn palette(ctx: &mut Context, palettes: &Value, mode: &str, opaque: bool) -> Result<()> {
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({
            "font": palettes["font"], "palette": palettes[mode],
            "preferences": {"reduceMotion": true, "reduceTransparency": opaque}
        }),
    )
}
mod clients;
mod focus;
mod paint;
mod pixels;
use paint::painted;
fn activate(ctx: &Context, kind: &str, is_utility: bool, pid: u32) -> Result<Value> {
    let target = exact_node(ctx, kind, is_utility, pid)?.ok_or("Owned native target missing")?;
    ctx.checked(&format!("[con_id={}] focus", target["id"]))?;
    wait("actual active target", || {
        Ok((state(ctx, kind, is_utility)?["active"] == true).then_some(()))
    })?;
    Ok(target)
}
fn snapshots(ctx: &Context) -> Result<[Value; 4]> {
    let snapshots = [
        state(ctx, "Files", false)?,
        state(ctx, "Settings", false)?,
        state(ctx, "Calendar", false)?,
        state(ctx, "Files", true)?,
    ];
    Ok(snapshots)
}
pub fn run(ctx: &mut Context, native: bool) -> Result<()> {
    let (palette_data, keyboard_index, folder) = clients::setup(ctx, native)?;
    let clients = clients::windows(ctx, &folder)?;
    let mut cases = Vec::new();
    for (mode, opaque) in [
        ("light", false),
        ("dark", false),
        ("light", true),
        ("dark", true),
    ] {
        clients::appearance(ctx, &palette_data, mode, opaque)?;
        for (kind, is_utility) in [
            ("Files", false),
            ("Settings", false),
            ("Calendar", false),
            ("Files", true),
        ] {
            let pid = ctx.children[clients[kind]].0.id();
            let target = activate(ctx, kind, is_utility, pid)?;
            let snapshots = snapshots(ctx)?;
            focus::inspect(
                &snapshots,
                &folder,
                mode,
                focus::Presentation { native, is_utility },
            )?;
            let (before, after) = focus::tab(ctx, kind, is_utility, keyboard_index)?;
            let name = format!(
                "{mode}-{}-{kind}{}.png",
                if opaque { "opaque" } else { "material" },
                if is_utility { "-utility" } else { "" }
            );
            ctx.picture(&name)?;
            let paint = painted(
                ctx,
                &ctx.opt.output.join(&name),
                &snapshots,
                &clients,
                native,
            )?;
            cases.push(json!({"mode":mode,"opaque":opaque,"kind":kind,"utility":is_utility,
                "pid":pid,"conId":target["id"],"states":snapshots,"focusBefore":before,"focusAfter":after,
                    "painted":paint}));
        }
    }
    report(ctx, &folder, native, cases)
}
fn report(ctx: &Context, folder: &Path, native: bool, cases: Vec<Value>) -> Result<()> {
    need(
        fs::read_to_string(folder.join("Private document.txt"))? == "Unchanged private fixture\n",
        "Private document contents changed",
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"frame":if native {"native"} else {"unified"},
        "cases":cases,"independentClients":3,"utilityOwner":"Files",
        "capabilities":{"independentOwnedClients":true,"utilityContextAndSelection":true,
            "liveInactiveSelections":true,"physicalTabRecipient":true,"compositorCapture":true}}),
    )?;
    Ok(())
}
