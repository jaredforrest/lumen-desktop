use super::*;

pub(super) fn desktop_behavior(f: &mut Fixture) -> Result<Vec<&'static str>> {
    desktop::initial(f)?;
    let mut checks = vec!["Desktop retains its menu and reserved work area on both outputs"];
    desktop::legacy(f, &mut checks)?;
    desktop::mouse(f)?;
    desktop::keyboard(f)?;
    desktop::client(f, &mut checks)?;
    desktop::switch_hide(f)?;
    desktop::restore(f, &mut checks)?;
    Ok(checks)
}

pub(super) fn automatic_behavior(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<i64> {
    let id = automatic::fullscreen(f)?;
    automatic::forward(f)?;
    automatic::reveal(f)?;
    automatic::dismiss(f)?;
    automatic::return_input(f, checks)?;
    automatic::keyboard(f, checks)?;
    Ok(id)
}

pub(super) fn live_preferences(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    id: i64,
) -> Result<()> {
    policy::fullscreen_only(f)?;
    policy::always_hide(f)?;
    policy::desktop(f, checks)?;
    policy::always_show(f)?;
    policy::automatic(f, checks)?;
    policy::global(f, id)?;
    policy::other_output(f, checks)?;
    Ok(())
}

pub(super) fn output_removal(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    id: i64,
) -> Result<()> {
    migration::local(f, id)?;
    migration::remove(f, id)?;
    let (rx, ry) = migration::position(f)?;
    migration::reveal(f, rx, ry)?;
    migration::dismiss(f, checks, rx, ry)?;
    migration::leave(f, id)?;
    let exit = migration::exit_button(f, id, rx, ry)?;
    migration::click_exit(f, checks, &exit)?;
    Ok(())
}
