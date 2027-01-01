use super::*;
mod display;
mod editor;
mod family;
mod groups;
mod watch;
pub(super) fn run(ctx: &mut Context) -> Result<()> {
    let (first, preexisting, first_before, watch) = editor::start(ctx)?;
    editor::open(ctx, &first)?;
    let initial = editor::assign_editor(ctx, &first, &preexisting, &first_before)?;
    editor::refresh(ctx)?;
    let mut checks = vec![
        "Actual Overview Return assigns native presentation without sticky, structural relocation, identity \
            replacement or changing preexisting sticky",
    ];
    editor::origin(ctx, &first, first_before, initial)?;
    let (third, fourth, fourth_initial) = editor::future(ctx)?;
    editor::output(ctx, &first, &fourth, fourth_initial)?;
    checks.push("Future instances project only on their own output while native origin IDs, rectangles and process \
        identities remain structural");
    let restarted_watch = watch::restart(ctx, &first, watch, &third, &fourth)?;
    watch::reset(ctx, &first, &preexisting, &third, &fourth)?;
    let fresh = watch::desktop(ctx, &first)?;
    checks.push("Watcher restart preserves exact managed ownership; clear and explicit desktop reverse only owned \
        projection and retain future-window logical assignment");
    check_assignments(ctx, &mut checks)?;
    check_groups(ctx, &mut checks)?;
    migrate_outputs(ctx, &first)?;
    display::processes(
        ctx,
        [first, preexisting, third, fourth, fresh],
        restarted_watch,
    )?;
    checks.push("Explicit display migration, disconnect fallback, reconnect and output addition preserve five existing \
        native processes and projection policy without cloning, with the restarted watcher still alive");
    report(ctx, &checks)
}
fn check_assignments(ctx: &mut Context, checks: &mut Vec<&'static str>) -> Result<()> {
    let tiled = watch::tiled(ctx)?;
    watch::fullscreen(ctx, &tiled)?;
    checks.push(
        "Tiled views remain tiled with active native membership; fullscreen independently suspends \
        presentation and exiting reconciles without erasing assignment",
    );
    let (relation, owned, parent_id, parent, owned_placement) = family::launch(ctx)?;
    let pending = family::assign_owned(ctx, &owned, (&parent_id, &parent), &owned_placement)?;
    family::pending(
        ctx,
        &owned,
        (&parent_id, &parent),
        owned_placement,
        &pending,
    )?;
    family::modal(ctx, relation, &owned, parent_id)?;
    family::detach(ctx, relation, owned)?;
    checks.push("Explicit utility assignment stages only its direct flag; unassigned other-app owner stays unassigned, \
        incomplete/modal families remain pending, and real unparent/unmodal converges without inherited authority; \
        exact helper rejects unknown commands");
    Ok(())
}
fn check_groups(ctx: &mut Context, checks: &mut Vec<&'static str>) -> Result<()> {
    let (grouped, grouped_peer, before_groups) = groups::start(ctx)?;
    groups::hidden(ctx, &grouped, &grouped_peer)?;
    let (grouped_before, peer_before, masks_before) =
        groups::project(ctx, &grouped, &grouped_peer)?;
    groups::placement_check(
        ctx,
        &grouped,
        &grouped_peer,
        before_groups,
        (grouped_before, peer_before),
    )?;
    groups::masks(ctx, &grouped, grouped_peer, masks_before)?;
    groups::disable(ctx, &grouped)?;
    checks.push("Capability-aware grouped assignment preserves complete group state, member structure and independent \
        masks without implicit ungrouping");
    Ok(())
}
fn report(ctx: &mut Context, checks: &[&str]) -> Result<()> {
    check_logs(ctx)?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"fixtureSourceHashes":fixture_hashes(ctx)?,"passed":true,"nativeProjection":true,"checks":checks,
                "effects":ctx.opt.effects,"liveSocketUnchanged":env::var("SWAYSOCK").ok()==ctx.original_socket,
                "fixtureSourceSha256":hash(&ctx.repo.join("tests/desktop/desktop-policy-rust/src/application.rs"))?}),
    )?;
    Ok(())
}
fn migrate_outputs(ctx: &mut Context, first: &Value) -> Result<()> {
    display::migrate(ctx, first)?;
    display::fallback(ctx, first)?;
    display::addition(ctx)
}
