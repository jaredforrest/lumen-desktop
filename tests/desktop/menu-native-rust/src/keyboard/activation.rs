use super::*;
fn show(f: &mut Fixture) -> Result<()> {
    f.call(
        "swaymsg",
        &["seat", "seat0", "cursor", "set", "1100", "700"],
    )?;
    f.pointer_command("m 0.5 0.5")?;
    exported_open(f)?;
    f.key(&["-k", "Down"])?;
    wait_true("disabled command skipped", || selected(f, 14))?;
    f.key(&["-k", "Right"])?;
    wait_true("deep semantic menu", || path(f, &[10, 14]))?;
    Ok(())
}
fn assistive(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let deep = wait("actual deep semantic action", || f.named("Deep Command"))?;
    require(deep.role == "menu item", "Deep action role missing")?;
    wait_true("actually painted parent and nested menu cards", || {
        painted_cards(f)
    })?;
    require(
        action(f, &deep.reference)?,
        "Deep assistive action declined",
    )?;
    wait_true("captured deep command once", || {
        Ok(events(f)?.last().is_some_and(|event| event["id"] == 141) && path(f, &[])?)
    })?;
    require(events(f)?.len() == 1, "Deep command repeated")?;
    checks.push("Assistive submenu command dispatches exactly once to the captured exporter");

    Ok(())
}
fn outside(f: &mut Fixture) -> Result<()> {
    exported_open(f)?;
    f.call(
        "swaymsg",
        &["seat", "seat0", "cursor", "set", "1100", "700"],
    )?;
    f.pointer_command("m 0.5 0.5")?;
    f.pointer_command("p")?;
    f.pointer_command("r")?;
    wait_true("outside click dismissal", || path(f, &[]))?;
    require(events(f)?.len() == 1, "Outside click dispatched")?;
    Ok(())
}
pub(super) fn run(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    show(f)?;
    assistive(f, checks)?;
    outside(f)?;
    Ok(())
}
