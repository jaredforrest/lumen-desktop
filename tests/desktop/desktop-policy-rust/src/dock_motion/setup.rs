use super::*;
pub(super) fn prepare(ctx: &mut Context) -> Result<()> {
    for (key, value) in [
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nonexistent"),
        ("PULSE_SERVER", "unix:/nonexistent"),
    ] {
        ctx.vars.insert(key.into(), value.into());
    }
    ctx.checked("output HEADLESS-1 resolution 1280x900 position 0 0")?;
    ctx.checked("output HEADLESS-2 disable")?;
    save(&ctx.root.0.join("settings.json"), &json!({}))?;
    ctx.vars.insert(
        "LUMEN_NIX_SETTINGS_ACTIVE".into(),
        path(&ctx.root.0.join("settings.json")),
    );
    ctx.vars.insert(
        "LUMEN_DOCK_MOTION_STORE".into(),
        path(&ctx.root.0.join("preferences.json")),
    );
    ctx.vars.insert(
        "LUMEN_DOCK_MOTION_WRITES".into(),
        path(&ctx.opt.output.join("writes.jsonl")),
    );
    let bin = ctx.root.0.join("bin");
    fs::create_dir(&bin)?;
    let exe = env::current_exe()?
        .parent()
        .ok_or("Fixture binary directory")?
        .join("dock_motion_settings");
    need(
        exe.is_file(),
        format!("Missing Rust settings fixture {}", exe.display()),
    )?;
    symlink(exe, bin.join("lumen-appearance"))?;
    let prior = ctx.vars.get("PATH").cloned().unwrap_or_default();
    ctx.vars
        .insert("PATH".into(), format!("{}:{prior}", bin.display()));
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["dark"],
        "preferences":{"dockSize":48,"dockMagnification":true,"reduceMotion":false,"reduceTransparency":true}}),
    )?;
    Ok(())
}
pub(super) fn instrument(ctx: &Context) -> Result<()> {
    let target = ctx.root.0.join("assets/shell/Dock.qml");
    let original = fs::read_to_string(&target)?;
    let needle = "    id: dock";
    let tooltip = "        screen:dock.screen;visible:dock.displayAllowed && dock.hovered>=0";
    need(
        original.matches(needle).count() == 1 && original.matches(tooltip).count() == 1,
        "Dock instrumentation anchors changed",
    )?;
    let addition = r#"
    property alias fixturePointer:pointerArea
    property alias fixtureTip:tip
    property alias fixtureTipLifecycle:tooltipLifecycle
    property alias fixtureTipWindow:fixtureTooltipWindow
    function fixtureTiles(){
        const result=[];
        function visit(item) {
            if (item.magnification !== undefined && item.itemData && item.index !== undefined) {
                const icon = item.children.find(child => child.iconSource !== undefined);
                result.push({key:item.itemData.key, index:item.index, magnification:item.magnification,
                             width:icon.width, base:item.itemData.canvas*dock.artworkScale});
            }
            for (const child of item.children || []) visit(child);
        }
        visit(surface);return result.sort((a,b)=>a.index-b.index);
    }
"#;
    let modified = original
        .replacen(needle, &format!("{needle}{addition}"), 1)
        .replacen(
            tooltip,
            &format!("        id:fixtureTooltipWindow\n{tooltip}"),
            1,
        );
    fs::write(&target, &modified)?;
    save(
        &ctx.opt.output.join("instrumentation.json"),
        &json!({
        "originalSha256":format!("{:x}",Sha256::digest(original.as_bytes())),
        "modifiedSha256":format!("{:x}",Sha256::digest(modified.as_bytes())),
        "roundtrip":modified.replacen(addition,"",1).replacen("        id:fixtureTooltipWindow\n","",1)==original,
        "scope":"Read-only pointer/tooltip aliases, tile geometry collector, and tooltip id only"}),
    )?;
    Ok(())
}
pub(super) fn ready(ctx: &mut Context) -> Result<Value> {
    ctx.pointer_start()?;
    wait("Dock readiness", || {
        let row = state(ctx)?;
        Ok((row["ready"] == true
            && row["busy"] == false
            && row["tiles"]
                .as_array()
                .is_some_and(|t| t.len() == keys(&row).unwrap_or_default().len()))
        .then_some(()))
    })?;
    let initial = state(ctx)?;
    need(
        initial["separators"][index(&initial, "fixture-recent")?] == true
            && initial["separators"][index(&initial, "folder:/synthetic/folder")?] == true,
        "Dock section separators missing",
    )?;
    Ok(initial)
}
pub(super) fn check_logs(ctx: &Context) -> Result<()> {
    ctx.picture("accepted.png")?;
    for file in ["shell.log", "shell-restart.log"] {
        let log = fs::read_to_string(ctx.opt.output.join(file))?;
        need(
            ![
                "ReferenceError",
                "TypeError",
                "Binding loop",
                "Failed to load",
            ]
            .iter()
            .any(|marker| log.contains(marker)),
            format!("Dock QML errors in {file}: {log}"),
        )?;
    }
    Ok(())
}
