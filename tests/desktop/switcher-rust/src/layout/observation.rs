use super::*;
pub(super) fn startup(ctx: &Context) -> Result<()> {
    fs::write(
        ctx.opt.output.join("layout-helper-startup.json"),
        ctx.named("lumen-shortcut-layout", &[])?,
    )?;
    fs::write(
        ctx.opt.output.join("layout-provider-startup.json"),
        ctx.named("swaymsg", &["-r", "-t", "get_seats"])?,
    )?;
    if ctx.opt.effects {
        let log = fs::read_to_string(ctx.opt.output.join("sway.log"))?;
        let renderer = log
            .lines()
            .find(|line| line.contains("GL renderer:"))
            .ok_or("Effects provider renderer identity was not logged")?;
        ensure(
            renderer.contains("llvmpipe") || renderer.contains("softpipe"),
            format!("Effects provider did not prove software rendering: {renderer}"),
        )?;
        fs::write(
            ctx.opt.output.join("renderer-proof.txt"),
            format!("{renderer}\n"),
        )?;
    }
    Ok(())
}
pub(super) fn observe_us(ctx: &Context, shell: u32) -> Result<Value> {
    let before = wait("native layout observation", || {
        let s = audit(ctx, shell, "status")?;
        save(&ctx.opt.output.join("layout-audit-startup.json"), &s)?;
        Ok((s["available"] == true && s["mode"] == "default").then_some(s))
    })?;
    ensure(
        before["rows"].as_array().is_some_and(|r| {
            r.iter()
                .any(|r| r["id"] == "fixture.plus" && r["collision"] == true)
        }),
        format!("US physical collision missing: {before}"),
    )?;
    Ok(before)
}
pub(super) fn paint(ctx: &Context, shell: u32) -> Result<Value> {
    ctx.named(
        "quickshell",
        &[
            "ipc",
            "--pid",
            &shell.to_string(),
            "call",
            "layoutAudit",
            "open",
        ],
    )?;
    let painted_us = wait("painted layout Settings", || {
        let s = audit(ctx, shell, "status")?;
        Ok((s["settings"] == true
            && s["keycapsVisible"] == true
            && s["painted"]
                .to_string()
                .contains("Physical shortcut collision"))
        .then_some(s))
    })?;
    ctx.named(
        "grim",
        &[
            "-o",
            "HEADLESS-1",
            &path(&ctx.opt.output.join("layout-settings-us.png")),
        ],
    )?;
    Ok(painted_us)
}
pub(super) fn observe_german(ctx: &Context, shell: u32, before: &Value) -> Result<Value> {
    let german = wait("German Settings label and collision recalculation", || {
        let s = audit(ctx, shell, "status")?;
        Ok((s["generation"] != before["generation"]
            && s["rows"].as_array().is_some_and(|r| {
                r.iter()
                    .any(|r| r["id"] == "fixture.plus" && r["collision"] == false)
            })
            && !s["painted"]
                .to_string()
                .contains("Physical shortcut collision"))
        .then_some(s))
    })?;
    Ok(german)
}
pub(super) fn verify_change(
    ctx: &Context,
    before: &Value,
    painted_us: &Value,
    german: &Value,
    commits: Value,
) -> Result<()> {
    ensure(
        german["keycapsVisible"] == true,
        "Updated physical labels are outside the actual Settings viewport",
    )?;
    ensure(
        before["keycaps"] != german["keycaps"],
        "Layout change retained stale physical keycaps",
    )?;
    ensure(
        painted_us["painted"]
            .to_string()
            .contains(before["keycaps"].as_str().ok_or("US keycaps unavailable")?),
        "Actual Settings did not paint US keycaps",
    )?;
    ensure(
        german["painted"].to_string().contains(
            german["keycaps"]
                .as_str()
                .ok_or("German keycaps unavailable")?,
        ),
        "Actual Settings did not paint changed German keycaps",
    )?;
    ensure(
        german["picker"]["commits"] == commits,
        "Layout change invoked switcher action",
    )?;
    ensure(
        !ctx.opt.output.join("unexpected-shortcut-action").exists(),
        "Layout change invoked bound command",
    )?;
    Ok(())
}
pub(super) fn capture(ctx: &Context, shell: u32, painted_us: &Value, german: &Value) -> Result<()> {
    save(
        &ctx.opt.output.join("layout-settings-before.json"),
        &painted_us,
    )?;
    ctx.named(
        "grim",
        &[
            "-o",
            "HEADLESS-1",
            &path(&ctx.opt.output.join("layout-settings-de.png")),
        ],
    )?;
    save(&ctx.opt.output.join("layout-settings-after.json"), &german)?;
    ctx.named(
        "quickshell",
        &[
            "ipc",
            "--pid",
            &shell.to_string(),
            "call",
            "layoutAudit",
            "close",
        ],
    )?;
    Ok(())
}
