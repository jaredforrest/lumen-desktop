use super::*;

pub(super) fn check_native(f: &mut Fixture) -> Result<(String, Value)> {
    native::compositor(f)?;
    let sleeper = native::open(f)?;
    native::scale(f)?;
    let original = native::placements(f)?;
    native::restore(f, &original)?;
    Ok((sleeper, original))
}

pub(super) fn check_controls(f: &mut Fixture, original: &Value) -> Result<()> {
    let (ticks, pointer) = pointer::observe(f)?;
    pointer::events(f, original, &ticks)?;
    pointer::margins(f, pointer)?;
    let (menu, menu_id) = layout::launch(f)?;
    layout::hover(f, pointer, &menu)?;
    layout::fill(f, pointer, &menu, menu_id)?;
    layout::fill_button(f)?;
    layout::toggle(f, original)?;
    layout::minimize(f, original)?;
    layout::close(f)?;
    Ok(())
}

pub(super) fn check_floating(f: &mut Fixture, sleeper: &str) -> Result<()> {
    floating::launch(f, sleeper)?;
    let before = floating::restore(f)?;
    floating::fill(f, &before)?;
    floating::bounds(f)?;
    floating::close(f)?;
    Ok(())
}

pub(super) fn check_tiled(f: &mut Fixture, sleeper: &str) -> Result<BTreeMap<String, Value>> {
    let before = tiled::restore(f, sleeper)?;
    tiled::hide(f)?;
    let desktop_before = tiled::unhide(f)?;
    tiled::show_desktop(f, &desktop_before)?;
    tiled::restore_focus(f)?;
    tiled::new_window(f, sleeper)?;
    Ok(before)
}

pub(super) fn check_desktop(
    f: &mut Fixture,
    sleeper: &str,
    before: &BTreeMap<String, Value>,
) -> Result<()> {
    let second = desktop::second_output(f, sleeper)?;
    let visible_before = desktop::hide(f)?;
    desktop::show(f, &second, &visible_before)?;
    desktop::hide_request(f)?;
    desktop::minimize_request(f)?;
    desktop::restore(f, before)?;
    Ok(())
}
