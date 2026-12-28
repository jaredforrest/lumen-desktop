use super::*;
pub(super) fn isolate(ctx: &mut Context) -> Result<String> {
    need(
        ctx.repo == Path::new("/source"),
        "Reduced motion requires private source mount",
    )?;
    need(
        env::var("HOME").ok().as_deref() == Some("/home/fixture"),
        "Reduced motion requires private HOME",
    )?;
    for dev in ["dri", "snd", "video0"] {
        need(
            !Path::new("/dev").join(dev).exists(),
            format!("Host device visible: {dev}"),
        )?;
    }
    ctx.vars
        .insert("LUMEN_UNIFIED_OWNED_HEADERS".into(), "1".into());
    for key in [
        "LUMEN_NATIVE_WINDOW_CONTROLS",
        "LUMEN_NATIVE_WINDOW_ACTIONS",
        "LUMEN_LAUNCH_SCOPES",
        "LUMEN_LOCK_PREVIEWS",
    ] {
        ctx.vars.insert(key.into(), "0".into());
    }
    let helper = ctx
        .vars
        .get("LUMEN_NOTIFICATION_HELPER")
        .cloned()
        .ok_or("Launcher must provide Rust notification helper")?;
    need(
        Path::new(&helper).is_file(),
        "Rust notification helper unavailable",
    )?;
    ctx.vars.insert(
        "LUMEN_NOTIFICATION_STATE".into(),
        path(&ctx.root.0.join("notification-history")),
    );
    save(
        &ctx.root.0.join("notification-policy.json"),
        &json!({"notifications":{"preview":"when_unlocked","policies":{}}}),
    )?;
    ctx.vars.insert(
        "LUMEN_NIX_SETTINGS_ACTIVE".into(),
        path(&ctx.root.0.join("notification-policy.json")),
    );
    Ok(helper)
}
pub(super) fn notifications(ctx: &mut Context, helper: &str) -> Result<Connection> {
    ctx.launch(&helper, &["serve"], "notifications.log", false)?;
    let connection = zbus::blocking::connection::Builder::address(
        ctx.vars
            .get("DBUS_SESSION_BUS_ADDRESS")
            .ok_or("Private bus address")?
            .as_str(),
    )?
    .build()?;
    wait("private unlocked observer", || {
        Ok((snapshot(&connection)?["lock"] == json!({"known":true,"locked":false})).then_some(()))
    })?;
    Ok(connection)
}
pub(super) fn launch(
    ctx: &mut Context,
    label: &str,
    reduced: bool,
) -> Result<(usize, u32, String)> {
    if ctx.opt.effects {
        ctx.checked(&format!(
            "animation_duration_ms {}",
            if reduced { 0 } else { 160 }
        ))?;
    }
    let qml = path(&ctx.qml);
    let shell = ctx.launch(
        "quickshell",
        &["--no-duplicate", "-p", &qml],
        &format!("{label}-shell.log"),
        false,
    )?;
    let pid = ctx.children[shell].0.id();
    ready(ctx, "motion preference and notification transport", |r| {
        r["reduced"] == reduced && r["notifications"]["available"] == true
    })?;
    ready(ctx, "initial Dock auto-hide", |r| {
        r["dock"]["revealed"] == false && r["dock"]["surfaceOpacity"] == 0
    })?;
    Ok((shell, pid, qml))
}
pub(super) fn restart(
    ctx: &mut Context,
    shell: usize,
    label: &str,
    reduced: bool,
    qml: &str,
) -> Result<usize> {
    ctx.children[shell].stop(libc::SIGTERM)?;
    let restart = ctx.launch(
        "quickshell",
        &["--no-duplicate", "-p", &qml],
        &format!("{label}-restart.log"),
        false,
    )?;
    ready(ctx, "shell reconnect", |r| {
        r["reduced"] == reduced && r["notifications"]["available"] == true
    })?;
    need(
        state(ctx)?["help"]["visible"] == false
            && state(ctx)?["notifications"]["rows"] == json!([]),
        "Restart retained ephemeral UI",
    )?;
    Ok(restart)
}
pub(super) fn input(ctx: &mut Context, keyboard: &mut Keyboard, restart: usize) -> Result<()> {
    ctx.ipc("focusDock", &[])?;
    ready(ctx, "restart Dock focus", |r| {
        r["dock"]["active"] == true && r["dock"]["keyboard"] == true
    })?;
    keyboard.key("Home")?;
    keyboard.key("Return")?;
    ready(ctx, "restart Help activation", |r| {
        r["help"]["active"] == true && r["help"]["search"] == true
    })?;
    keyboard.text("Dock")?;
    ready(ctx, "restart input", |r| r["help"]["query"] == "Dock")?;
    keyboard.key("Escape")?;
    ready(ctx, "restart Help close", |r| r["help"]["visible"] == false)?;
    ctx.children[restart].stop(libc::SIGTERM)?;
    Ok(())
}
pub(super) fn logs(ctx: &Context, label: &str) -> Result<()> {
    clean_log(ctx, &format!("{label}-shell.log"))?;
    clean_log(ctx, &format!("{label}-restart.log"))?;
    Ok(())
}
