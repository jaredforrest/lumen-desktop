//! Normal and reduced motion using production components and private providers.
use super::*;
use crate::physical_keyboard::Keyboard;
use std::collections::HashMap;
use zbus::blocking::{Connection, Proxy};

fn state(ctx: &Context) -> Result<Value> {
    let row: Value = serde_json::from_str(&ctx.ipc("state", &[])?)?;
    save(&ctx.opt.output.join("last-ui.json"), &row)?;
    Ok(row)
}
fn ready(ctx: &Context, label: &str, predicate: impl Fn(&Value) -> bool) -> Result<Value> {
    wait(label, || {
        let row = state(ctx)?;
        Ok(predicate(&row).then_some(row))
    })
}
fn n(row: &Value) -> f64 {
    row.as_f64().unwrap_or(0.)
}
fn settled(row: &Value) -> bool {
    row["dock"]["icons"].as_array().is_some_and(|icons| {
        !icons.is_empty()
            && icons
                .iter()
                .all(|i| (n(&i["width"]) - n(&i["target"])).abs() < 0.02)
    })
}
fn trace(ctx: &Context) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.ipc("endTrace", &[])?)?)
}
fn help(ctx: &Context, pid: u32) -> Result<Option<Value>> {
    Ok(find_node(&ctx.tree()?, |r| {
        r["pid"] == pid && r["name"] == "Desktop Help"
    }))
}
fn workspace(ctx: &Context) -> Result<String> {
    let rows = ctx.sway(&["-t", "get_workspaces"])?;
    Ok(rows
        .as_array()
        .ok_or("Workspaces")?
        .iter()
        .find(|r| r["focused"] == true)
        .and_then(|r| r["name"].as_str())
        .unwrap_or("")
        .into())
}
fn notify(connection: &Connection) -> Result<u32> {
    let proxy = Proxy::new(
        connection,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )?;
    let hints: HashMap<&str, zbus::zvariant::Value<'_>> = HashMap::new();
    Ok(proxy.call(
        "Notify",
        &(
            "Private motion producer",
            0u32,
            "",
            "Motion receipt",
            "Private synthetic body",
            Vec::<&str>::new(),
            hints,
            5000i32,
        ),
    )?)
}
fn snapshot(connection: &Connection) -> Result<Value> {
    let proxy = Proxy::new(
        connection,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.lumendesktop.Notifications",
    )?;
    let raw: String = proxy.call("Snapshot", &())?;
    Ok(serde_json::from_str(&raw)?)
}
fn preference(ctx: &Context, palette: &Value, reduced: bool) -> Result<()> {
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["light"],"preferences":{"reduceMotion":reduced,
                    "reduceTransparency":true,"dockAutoHide":true,"dockMagnification":true,"dockSize":48}}),
    )
}
fn clean_log(ctx: &Context, file: &str) -> Result<()> {
    let log = fs::read_to_string(ctx.opt.output.join(file))?;
    need(
        ![
            "ReferenceError",
            "TypeError",
            "binding loop",
            "Failed to load",
        ]
        .iter()
        .any(|m| log.contains(m)),
        format!("QML error in {file}: {log}"),
    )
}

mod banners;
mod dock;
mod pixels;
mod shell;
mod windows;
fn navigate(ctx: &mut Context, keyboard: &mut Keyboard, pid: u32) -> Result<()> {
    dock::cancel(ctx, keyboard)?;
    dock::open(ctx, keyboard, pid)?;
    dock::search(ctx, keyboard, pid)?;
    dock::reopen(ctx, keyboard)?;
    let id = windows::restore(ctx, pid)?;
    windows::switch(ctx, keyboard, id)?;
    windows::cancel(ctx, keyboard)?;
    windows::confirm(ctx, keyboard, id)
}
fn alerts(ctx: &mut Context, label: &str, connection: &Connection, reduced: bool) -> Result<Value> {
    banners::hud(ctx, label)?;
    let (notification_id, arrival, banner_trace) = banners::observe(ctx, connection, reduced)?;
    banners::paint(ctx, label, &arrival)?;
    banners::dismiss(ctx, &arrival, notification_id)?;
    Ok(banner_trace)
}
fn scenario(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    palette: &Value,
    connection: &Connection,
    reduced: bool,
) -> Result<Value> {
    let label = if reduced { "reduced" } else { "normal" };
    preference(ctx, &palette, reduced)?;

    let (shell, pid, qml) = shell::launch(ctx, label, reduced)?;
    let dock_trace = dock::measure(ctx, reduced)?;
    navigate(ctx, keyboard, pid)?;
    let banner_trace = alerts(ctx, label, connection, reduced)?;
    let normalized = windows::normalize(ctx, pid)?;
    let record = json!({"reduced":reduced,"normalized":normalized,"dockTrace":dock_trace,"bannerTrace":banner_trace,
            "checks":15});
    let restart = shell::restart(ctx, shell, label, reduced, &qml)?;
    shell::input(ctx, keyboard, restart)?;
    shell::logs(ctx, label)?;
    Ok(record)
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let helper = shell::isolate(ctx)?;
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    preference(ctx, &palette, false)?;
    let connection = shell::notifications(ctx, &helper)?;
    let mut keyboard = Keyboard::start(ctx, "keyboard.log")?;
    ctx.pointer_start()?;
    let mut records = Vec::new();
    for reduced in [false, true] {
        records.push(scenario(
            ctx,
            &mut keyboard,
            &palette,
            &connection,
            reduced,
        )?);
    }
    need(
        records[0]["normalized"] == records[1]["normalized"],
        format!("Final state differs: {records:?}"),
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"cases":records,"capabilities":{"normalReducedFinalStateParity":true,
                    "physicalDockNavigationCancelActivate":true,"capturedNativeMinimizeRestore":true,
                    "physicalWorkspaceSwitch":true,"physicalDefaultSessionCancel":true,
                    "realNotificationProviderAndPhysicalDismiss":true,"hudPresented":true,"restartInput":true,
                    "menuBarFade":false,"screenSaverMotion":false,"allNavigationScenarios":false},
                "scope":"Isolated engineering lifecycle differential; no reference timings or live desktop changes"}),
    )?;
    println!("PASS reduced motion lifecycle");
    Ok(())
}
