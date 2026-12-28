//! Live Calendar detail actions at enlarged text, with physical keyboard input.
use super::*;

fn state(ctx: &Context) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.ipc("state", &[])?)?)
}

fn shown(ctx: &Context, label: &str) -> Result<()> {
    wait(label, || {
        let row = state(ctx)?;
        Ok((row["focus"] == label).then_some(()))
    })
}

mod paint;
use paint::paint;
fn configure(ctx: &mut Context) -> Result<()> {
    for (key, value) in [
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NEARBY_SHARING_PROVIDER", ""),
        ("LUMEN_FIXTURE_CALENDAR_NATIVE", "true"),
    ] {
        ctx.vars.insert(key.into(), value.into());
    }
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["light"],
        "preferences":{"textScale":1.5,"reduceMotion":true,"reduceTransparency":true}}),
    )?;
    let source = fs::read_to_string(&ctx.qml)?;
    fs::write(
        &ctx.qml,
        source.replace("__PALETTES__", &serde_json::to_string(&palette)?),
    )?;
    Ok(())
}
fn launch(ctx: &mut Context) -> Result<(u32, PathBuf)> {
    let bin = ctx.root.0.join("bin");
    fs::create_dir(&bin)?;
    let provider = std::env::current_exe()?
        .parent()
        .ok_or("Fixture bin directory missing")?
        .join("calendar_detail_provider");
    symlink(provider, bin.join("lumen-calendar"))?;
    let old_path = ctx.vars.get("PATH").cloned().unwrap_or_default();
    ctx.vars
        .insert("PATH".into(), format!("{}:{old_path}", bin.display()));
    let actions = ctx.opt.output.join("provider-actions.jsonl");
    ctx.vars
        .insert("LUMEN_FIXTURE_CALENDAR_ACTIONS".into(), path(&actions));
    let qml = path(&ctx.qml);
    let shell = ctx.launch(
        "quickshell",
        &["--no-duplicate", "-p", &qml],
        "calendar-detail-typography-shell.log",
        false,
    )?;
    ctx.launch(
        "wtype",
        &["-s", "60000"],
        "calendar-detail-typography-keyboard.log",
        false,
    )?;
    wait("Calendar details IPC", || {
        Ok((ctx.ipc("ready", &[])? == "true").then_some(()))
    })?;
    let shell_pid = ctx.children[shell].0.id();
    Ok((shell_pid, actions))
}
fn open(ctx: &Context, mode: &str) -> Result<()> {
    ctx.ipc("open", &[mode])?;
    wait("Calendar event loaded", || {
        let row = state(ctx)?;
        Ok((row["active"] == true
            && row["loaded"] == true
            && row["busy"] == false
            && row["events"] == 1)
            .then_some(()))
    })?;
    ctx.ipc("details", &[])?;
    wait("Calendar details shown", || {
        let row = state(ctx)?;
        Ok((row["detail"] == "private-event" && row["inspector"] == true).then_some(()))
    })?;
    Ok(())
}
fn create(ctx: &Context, mode: &str, shell_pid: u32) -> Result<Value> {
    ctx.ipc("focus", &["New Event…"])?;
    shown(ctx, "New Event…")?;
    let receipt = paint(ctx, shell_pid, &format!("{mode}-new-event"))?;
    ctx.key(&["-k", "Return"])?;
    wait("New Event editor", || {
        let row = state(ctx)?;
        Ok((row["editing"] == true && row["focus"] == "Event title").then_some(()))
    })?;
    Ok(json!({"mode":mode,"case":"new-event","painted":receipt,"state":state(ctx)?}))
}
fn cancel(ctx: &Context, mode: &str) -> Result<Value> {
    ctx.ipc("focus", &["Cancel"])?;
    shown(ctx, "Cancel")?;
    ctx.key(&["-k", "Return"])?;
    wait("Cancel returns to details", || {
        Ok((state(ctx)?["editing"] == false).then_some(()))
    })?;
    need(
        state(ctx)?["detail"] == "private-event",
        "Cancel lost selected Calendar event",
    )?;
    Ok(json!({"mode":mode,"case":"cancel","state":state(ctx)?}))
}
fn edit(ctx: &Context, mode: &str, shell_pid: u32) -> Result<Value> {
    ctx.ipc("focus", &["Edit Occurrence…"])?;
    shown(ctx, "Edit Occurrence…")?;
    let receipt = paint(ctx, shell_pid, &format!("{mode}-edit-event"))?;
    ctx.key(&["-k", "Return"])?;
    wait("Edit Occurrence editor", || {
        let row = state(ctx)?;
        Ok((row["editing"] == true && row["focus"] == "Event title").then_some(()))
    })?;
    ctx.key(&["-k", "Escape"])?;
    wait("Escape closes Calendar details", || {
        let row = state(ctx)?;
        Ok((row["editing"] == false && row["inspector"] == false).then_some(()))
    })?;
    Ok(json!({"mode":mode,"case":"edit-escape","painted":receipt,"state":state(ctx)?}))
}
fn accounts(ctx: &Context, mode: &str, shell_pid: u32) -> Result<Value> {
    ctx.ipc("details", &[])?;
    ctx.ipc("focus", &["iCloud Accounts…"])?;
    shown(ctx, "iCloud Accounts…")?;
    ctx.key(&["-k", "Tab"])?;
    shown(ctx, "Google Accounts…")?;
    let receipt = paint(ctx, shell_pid, &format!("{mode}-accounts"))?;
    let before = number(&state(ctx)?["accounts"])?;
    ctx.key(&["-k", "Return"])?;
    wait("Google account stub", || {
        Ok((state(ctx)?["accounts"] == before + 1).then_some(()))
    })?;
    Ok(json!({"mode":mode,"case":"accounts-tab","painted":receipt,"state":state(ctx)?}))
}
fn report(ctx: &Context, actions: &Path, cases: &[Value]) -> Result<()> {
    for line in fs::read_to_string(&actions)?.lines() {
        let request: Value = serde_json::from_str(line)?;
        need(
            request["action"] == "list" || request["action"] == "load",
            format!("Mutating Calendar request: {request}"),
        )?;
    }
    let log = fs::read_to_string(ctx.opt.output.join("calendar-detail-typography-shell.log"))?;
    need(
        !["ReferenceError", "TypeError", "binding loop"]
            .iter()
            .any(|marker| log.contains(marker)),
        format!("Calendar QML errors: {log}"),
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"cases":cases}),
    )?;
    println!("PASS Calendar detail native keyboard and paint in two modes");
    Ok(())
}
pub fn run(ctx: &mut Context) -> Result<()> {
    configure(ctx)?;
    let (shell_pid, actions) = launch(ctx)?;
    let mut cases = Vec::new();
    for mode in ["light", "dark"] {
        open(ctx, mode)?;
        cases.push(create(ctx, mode, shell_pid)?);
        cases.push(cancel(ctx, mode)?);
        cases.push(edit(ctx, mode, shell_pid)?);
        cases.push(accounts(ctx, mode, shell_pid)?);
        ctx.key(&["-k", "Escape"])?;
        wait("Calendar details Escape", || {
            Ok((state(ctx)?["inspector"] == false).then_some(()))
        })?;
    }
    report(ctx, &actions, &cases)
}
