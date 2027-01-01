//! Actual managed X11 presentation; shares the private XRes/keyboard harness.
use super::*;
#[cfg(test)]
use wire::decimal;
use wire::{apply, client_fullscreen, current, identity, metadata, refuse, request, save, state};
fn tiled_groups(f: &mut Fixture) -> Result<()> {
    let (groups, tiled) = groups::enable(f)?;
    let group = groups::add(f, &tiled, &groups)?;
    groups::select(f, group)?;
    let (tiled, peer, before_groups, before) = groups::project(f)?;
    let a = groups::verify(f, &before_groups, &before)?;
    let origin = groups::switch(f, &a)?;
    groups::verify_placement(f, &tiled, &peer, &origin)?;
    groups::restore(f)?;
    groups::clear(f, &tiled, &peer, &before_groups)?;
    Ok(())
}
pub(super) fn run(f: &mut Fixture, options: &Options) -> Result<()> {
    let (native, first) = provider::probe(f)?;
    if options.projection_groups {
        require(
            native && !options.without_xres,
            "Group-only causal case requires actual native projection and XRes",
        )?;
        tiled_groups(f)?;
        return Ok(());
    }
    let old_role = provider::old_role(f, native, &first)?;
    if !native || old_role {
        provider::require_legacy(f, Provider { native, old_role }, &first)?;
        provider::sticky(f, &first)?;
        return Ok(());
    }
    if options.without_xres {
        provider::unknown_pid(f)?;
        return Ok(());
    }
    project_owned(f, &first)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decimal_identity_is_bounded_canonical_and_positive_where_required() {
        assert!(decimal(&json!("0"), false));
        assert!(!decimal(&json!("0"), true));
        assert!(decimal(&json!("18446744073709551615"), true));
        for bad in [
            json!("01"),
            json!(1),
            json!("18446744073709551616"),
            json!("-1"),
            json!(""),
        ] {
            assert!(!decimal(&bad, false));
        }
    }
}
mod family;
mod groups;
mod presentation;
mod provider;
mod wire;

fn exercise_projection(f: &mut Fixture) -> Result<(Value, Value)> {
    let (first, origin, retained) = presentation::enable(f)?;

    presentation::verify(f, &origin, &retained)?;

    presentation::fullscreen(f, &origin)?;

    let (before, after) = presentation::background(f)?;

    presentation::check_background(f, &before, &after)?;

    Ok((first, origin))
}

fn exercise_family(f: &mut Fixture, first: &Value, origin: &Value) -> Result<()> {
    let utility = family::map(f, first)?;

    let utility_identity = family::pending(f, &utility)?;

    family::enable(f, origin, &utility, &utility_identity)?;

    family::modal(f)?;

    family::refuse_modal(f)?;

    family::detach(f)?;

    family::stale(f)?;

    family::clear(f, first, origin)?;

    Ok(())
}

fn project_owned(f: &mut Fixture, first: &Value) -> Result<()> {
    provider::verify_owner(f, first)?;

    let (first, origin) = exercise_projection(f)?;

    exercise_family(f, &first, &origin)?;

    tiled_groups(f)?;
    Ok(())
}

struct Provider {
    native: bool,
    old_role: bool,
}
enum Expected {
    Enabled,
    Disabled,
    Pending,
    Unsupported,
}
