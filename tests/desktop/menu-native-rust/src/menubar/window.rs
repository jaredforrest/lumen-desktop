use super::*;
fn close(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.client("menu-held")?;
    f.open_menu("Application", "menu-held")?;
    let close = wait("pointer close row", || f.named("Close Window"))?;
    f.point(&close.reference)?;
    f.pointer_command("p")?;
    f.ipc("retarget", &["menu-bystander"])?;
    f.pointer_command("r")?;
    wait_true("pointer captured close", || {
        Ok(!window(&f.state()?, "menu-held"))
    })?;
    require(
        window(&f.state()?, "menu-bystander"),
        "Pointer close hit bystander",
    )?;
    checks.push(
        "Actual pointer press and release retain the original window rather than mutable selection",
    );
    Ok(())
}
fn retire_pressed(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let held = f.client("menu-held")?;
    f.open_menu("Application", "menu-held")?;
    let close = wait("held doomed close row", || f.named("Close Window"))?;
    f.point(&close.reference)?;
    f.pointer_command("p")?;
    replace(f, held)?;
    let state = f.state()?;
    require(
        window(&state, "menu-held") && state["focuses"] == json!([]),
        format!("Destroyed pressed row retargeted: {state}"),
    )?;
    f.key(&["-k", "Escape"])?;
    wait_true("held cancellation Escape", || Ok(f.state()?["menu"] == ""))?;
    checks.push(
        "Destroyed pressed row cancels and cannot close a newly created same-app replacement",
    );
    Ok(())
}
fn retire_semantic(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let doomed_client = f.client("menu-doomed")?;
    f.client("menu-other")?;
    f.open_menu("Window", "menu-bystander")?;
    let doomed = wait("semantic native window row", || f.named("menu-doomed"))?;
    require(
        doomed.role == "menu item" && doomed.enabled,
        "Native window row is not enabled",
    )?;
    navigate(f)?;
    f.stop(doomed_client)?;
    f.key(&["-k", "Return"])?;
    require(
        f.state()?["focuses"] == json!([]),
        "Removed row acquired new keyboard target",
    )?;
    let _ = f.action(&doomed.reference);
    let state = f.state()?;
    require(
        state["focuses"] == json!([]) && window(&state, "menu-other"),
        "Destroyed AT-SPI reference retargeted",
    )?;
    checks.push(
        "Removed keyboard row and destroyed AT-SPI reference cannot retarget the replacement index",
    );
    Ok(())
}
fn focus(f: &mut Fixture) -> Result<()> {
    f.key(&["-k", "Escape"])?;
    wait_true("Escape dismissal", || Ok(f.state()?["menu"] == ""))?;
    f.open_menu("Window", "menu-bystander")?;
    let other = wait("remaining native row", || f.named("menu-other"))?;
    require(f.focus(&other.reference)?, "Assistive focus rejected")?;
    wait_true("assistive focus selection", || {
        Ok(f.named("menu-other")?.is_some_and(|row| row.focused))
    })?;
    f.key(&["-k", "Return"])?;
    wait_true("Return after actual assistive focus once", || {
        let state = f.state()?;
        Ok(state["focuses"] == json!(["menu-other"])
            && state["active"] == "menu-other"
            && state["bridge"]["appName"] == "menu-other"
            && state["menu"] == "")
    })?;
    Ok(())
}
fn activate(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.open_menu("Window", "menu-bystander")?;
    let other = wait("fresh assistive row", || f.named("menu-other"))?;
    require(
        f.action(&other.reference)?,
        "Assistive native action declined",
    )?;
    wait_true("assistive exact native focus once", || {
        let state = f.state()?;
        Ok(state["focuses"] == json!(["menu-other"])
            && state["active"] == "menu-other"
            && state["bridge"]["appName"] == "menu-other")
    })?;
    require(f.state()?["menu"] == "", "Assistive action retained menu")?;
    checks.push("Actual assistive menu-item action focuses its captured live window once");
    Ok(())
}
fn replace(f: &mut Fixture, held: usize) -> Result<()> {
    f.stop(held)?;
    wait_true("removed held client", || {
        Ok(!window(&f.state()?, "menu-held"))
    })?;
    f.client("menu-held")?;
    f.pointer_command("r")?;
    Ok(())
}
fn navigate(f: &mut Fixture) -> Result<()> {
    for _ in 0..12 {
        f.key(&["-k", "Down"])?;
        if f.named("menu-doomed")?.is_some_and(|row| row.focused) {
            break;
        }
    }
    require(
        f.named("menu-doomed")?.is_some_and(|row| row.focused),
        "Doomed row did not receive keyboard focus",
    )?;
    Ok(())
}
pub(super) fn run(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    close(f, checks)?;
    retire_pressed(f, checks)?;
    retire_semantic(f, checks)?;
    focus(f)?;
    activate(f, checks)?;
    Ok(())
}
