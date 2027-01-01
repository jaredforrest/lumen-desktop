//! Real xdg-shell fullscreen ingress; all receipts describe owned disposable views.
use super::*;
use client::{launch, rows, send, unchanged};
use std::io::Write;
use std::path::{Path, PathBuf};
pub(super) fn family_bounds(f: &mut Fixture) -> Result<()> {
    let (client, id, log) = launch(f, false, "bounded-family")?;
    let pid = f.processes[client].0.id();
    request(f, &operation(&view(f, id)?, true)?, None)?;
    let origin = view(f, id)?["lumen_all_desktops"]["origin_workspace"].clone();
    bounds::extend(f, client, id, &log, pid)?;
    let members = bounds::collect(f, pid)?;
    let before = bounds::verify_members(f, &members)?;
    let raised = bounds::raise(f, id, &members, &before)?;
    let overflow = bounds::overflow(f, Client { client, log: &log }, pid, id, &raised)?;
    bounds::verify_overflow(f, id, &origin, &overflow)?;
    bounds::refuse_overflow(f, &overflow)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":4}),
    )
}
pub(super) fn family(f: &mut Fixture, primary: u64) -> Result<()> {
    let (client, id, log) = launch(f, false, "family-protocol")?;
    let (child_id, owner) = modal_family(f, id, client, &log)?;
    let owned_id = owned_family(f, id, client, &log, child_id)?;
    let background_id = background_modal(
        f,
        id,
        Client { client, log: &log },
        primary,
        (owned_id, &owner),
    )?;
    utility_child(f, id, client, &log, background_id)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":12}),
    )
}
pub(super) fn run(f: &mut Fixture, primary: u64) -> Result<()> {
    let (fixed, fixed_id, fixed_log, before) = fullscreen::launch_fixed(f)?;
    fullscreen::verify_fixed(f, fixed, fixed_id, &fixed_log, before)?;
    fullscreen::second_output(f)?;
    let (client, id, log) = launch(f, false, "ordinary-protocol")?;
    let origin = fullscreen::project(f, id, primary)?;
    fullscreen::modal(f, id, client, &log)?;
    fullscreen::reject_modal(f, primary, id, Client { client, log: &log }, &origin)?;
    fullscreen::foreground(f, client, &log, id, &origin)?;
    fullscreen::explicit(f, id, &origin)?;
    fullscreen::move_output(f, id)?;
    fullscreen::remove_output(f, id)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":8,"origin":origin,"final":f.tree()?,"scope":"Real fixed-size role refusal; \
            acknowledged background native fullscreen no/same/other-output requests; suspended modal-owner same-output \
            refusal; foreground native and standard global fullscreen usable origin; explicit move/output removal and \
            stale-origin refusal"}),
    )?;
    Ok(())
}
#[path = "projection_protocol/background.rs"]
mod background;
#[path = "projection_protocol/bounds.rs"]
mod bounds;
#[path = "projection_protocol/client.rs"]
mod client;
#[path = "projection_protocol/family_views.rs"]
mod family_views;
#[path = "projection_protocol/fullscreen.rs"]
mod fullscreen;
#[path = "projection_protocol/utility.rs"]
mod utility;

fn modal_family(
    f: &mut Fixture,
    id: u64,
    client: usize,
    log: &std::path::Path,
) -> Result<(u64, Value)> {
    let (before, owner_before) = family_views::focus_owner(f, id)?;

    let (child, owner, current) =
        family_views::present_modal(f, client, id, log, (&before, &owner_before))?;

    family_views::verify_owner(&child, &owner, &current)?;

    let child_id = family_views::refuse_modal(f, &child)?;

    Ok((child_id, owner))
}

fn owned_family(
    f: &mut Fixture,
    id: u64,
    client: usize,
    log: &std::path::Path,
    child_id: u64,
) -> Result<u64> {
    let (owned_id, owned) = family_views::present_owned(f, client, log, id, child_id)?;

    family_views::pending(f, id, &owned)?;

    family_views::project_pair(f, id, owned_id)?;

    let (before_clear, after_clear) = family_views::clear(f, id, owned_id)?;

    family_views::verify_clear(f, &before_clear, &after_clear)?;

    Ok(owned_id)
}

fn background_modal(
    f: &mut Fixture,
    id: u64,
    Client { client, log }: Client<'_>,
    primary: u64,
    (owned_id, owner): (u64, &Value),
) -> Result<u64> {
    let (background, background_focus) = background::present(f, client, log, primary, owned_id)?;

    let background_id = background::verify(f, id, &background, background_focus)?;

    background::launch_shell(f, &background)?;

    background::choose(f)?;

    background::verify_choice(f, owner, background_id)?;

    Ok(background_id)
}

fn utility_child(
    f: &mut Fixture,
    id: u64,
    client: usize,
    log: &std::path::Path,
    background_id: u64,
) -> Result<()> {
    let utility_id = utility::present_utility(f, client, id, log, background_id)?;

    utility::parent_assignment(f, id, utility_id)?;

    utility::assign_utility(f, id, utility_id)?;

    utility::unparent(f, id, utility_id, client, log)?;

    utility::independent(f, id, utility_id)?;

    Ok(())
}

struct Client<'a> {
    client: usize,
    log: &'a std::path::Path,
}
