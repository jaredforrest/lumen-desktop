use super::*;
mod display;
mod editor;
mod family;
mod groups;
mod placement;
pub(super) fn run(ctx: &mut Context) -> Result<()> {
    let (first, preexisting, watch) = editor::start(ctx)?;
    editor::focus(ctx)?;
    editor::refresh(ctx)?;
    let mut checks = vec![
        "Production Overview exposes one typed all-desktop choice and real Return assigns all current eligible \
            instances without replacing application identity",
    ];
    let third = editor::future(ctx, &first)?;
    let fourth = editor::output(ctx, &first)?;
    checks.push("Future windows and separate application instances follow every desktop only on their own output, \
        without physical-display cloning");
    editor::restart(ctx, &first, &preexisting, watch, &third, &fourth)?;
    checks.push("Watcher restart retains exact session/container/process-birth ownership; clearing removes only \
        managed stickiness and preserves preexisting sticky");
    let target = placement::assign_all(ctx, &first)?;
    placement::unstick(ctx, &first, &preexisting, &target)?;
    let fresh = placement::fresh_editor(ctx)?;
    checks.push("Changing to an explicit desktop preserves its logical target and future-window placement, removes \
        only policy stickiness, and preserves native windows");
    check_assignments(ctx, &mut checks)?;
    check_groups(ctx, &mut checks)?;
    display::migrate(ctx, &first)?;
    display::fallback(ctx, &first)?;
    display::addition(ctx)?;
    checks.push("Explicit output migration, disconnect fallback, reconnect and output addition retain exactly the \
        existing instances and sticky policy, never clone windows or steal focus");
    display::processes(first, preexisting, third, fourth, fresh)?;
    report(ctx, &checks)
}
fn check_assignments(ctx: &mut Context, checks: &mut Vec<&'static str>) -> Result<()> {
    let tiled = placement::tiled(ctx)?;
    placement::pending(ctx, &tiled)?;
    placement::fullscreen(ctx, tiled)?;
    checks.push("Tiled and fullscreen instances report pending without forced layout conversion; leaving unsupported \
        state reconciles the persistent application policy");
    let (relation, owned) = family::launch(ctx)?;
    family::assign_owned(ctx, &owned)?;
    family::modal(ctx, relation, &owned)?;
    family::detach(ctx, relation, &owned)?;
    checks.push("Protocol-owned and modal windows remain with their parent with an explicit reason; role changes \
        without window events reconcile only after the native parent/modal constraint clears");
    family::unknown(ctx, relation)?;
    checks.push("Exact native helper rejects an unknown command with nonzero exit and no false acknowledgement");
    Ok(())
}
fn check_groups(ctx: &mut Context, checks: &mut Vec<&'static str>) -> Result<()> {
    let grouped = groups::start(ctx)?;
    groups::reject(ctx, grouped)?;
    groups::disable(ctx)?;
    checks.push("Existing group membership rejects the complete assignment transaction before persistence; no implicit \
        ungroup or partial application update");
    Ok(())
}
fn report(ctx: &mut Context, checks: &[&str]) -> Result<()> {
    display::logs(ctx)?;
    let client = ctx.opt.client.as_ref().ok_or("Missing client")?;
    let mut sources = serde_json::Map::new();
    for relative in [
        "res/lumen-desktop/spaces/src/main.rs",
        "res/lumen-desktop/spaces/src/lib.rs",
        "res/lumen-desktop/spaces/src/bin/lumen-window-overview.rs",
        "res/lumen-desktop/shell/WindowOverview.qml",
        "tests/desktop/wayland-fixtures/Cargo.toml",
        "tests/desktop/wayland-fixtures/Cargo.lock",
        "tests/desktop/wayland-fixtures/src/lib.rs",
        "tests/desktop/wayland-fixtures/src/windows.rs",
        "tests/desktop/wayland-fixtures/src/commands.rs",
        "tests/desktop/wayland-fixtures/src/input.rs",
        "tests/desktop/wayland-fixtures/src/dispatch.rs",
        "tests/desktop/wayland-fixtures/src/bin/lumen-test-window-relationships.rs",
        "res/lumen-desktop/shell/OverviewWindowCard.qml",
    ] {
        sources.insert(relative.into(), json!(hash(&ctx.repo.join(relative))?));
    }
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"fixtureSourceHashes":fixture_hashes(ctx)?,"passed":true,"checks":checks,
                "liveSocketUnchanged":env::var("SWAYSOCK").ok()==ctx.original_socket,"effects":ctx.opt.effects,
                "helper":{"path":path(client),"sha256":hash(client)?,
                    "sourceSha256":hash(&ctx.repo.join("tests/desktop/wayland-fixtures/src/lib.rs"))?},
                "sourceHashes":sources}),
    )?;
    Ok(())
}
