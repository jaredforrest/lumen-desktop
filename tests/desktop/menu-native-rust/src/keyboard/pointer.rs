use super::*;
fn stale(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    exported_open(f)?;
    f.key(&["-k", "Down"])?;
    wait_true("captured same-ID row", || selected(f, 13))?;
    let stale = wait("old accessibility generation", || {
        f.named("Checked Command")
    })?;
    let revision = state(f)?["bridge"]["revision"]
        .as_u64()
        .ok_or("Missing revision")?;
    exporter_call(f, "Change", Some("revision"))?;
    wait_true("same-ID generation invalidates selection", || {
        let state = state(f)?;
        Ok(state["bridge"]["revision"] == revision + 1 && state["selection"].is_null())
    })?;
    f.key(&["-k", "Return"])?;
    require(events(f)?.is_empty(), "Changed same-ID row dispatched")?;
    let _ = action(f, &stale.reference);
    require(
        events(f)?.is_empty(),
        "Stale accessibility generation dispatched",
    )?;
    checks.push("Real same-ID unchanged-label revision invalidates keyboard and stale accessibility actions");
    Ok(())
}
fn press(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let checked = wait("fresh row", || f.named("Checked Command"))?;
    f.point(&checked.reference)?;
    f.pointer_command("p")?;
    let revision = state(f)?["bridge"]["revision"]
        .as_u64()
        .ok_or("Missing revision")?;
    exporter_call(f, "Change", Some("disable"))?;
    wait_true("held row disabled", || {
        Ok(state(f)?["bridge"]["revision"] == revision + 1)
    })?;
    f.pointer_command("r")?;
    require(events(f)?.is_empty(), "Disabled pressed row dispatched")?;
    checks.push(
        "Real pointer press followed by exporter update cannot activate a replaced disabled row",
    );

    Ok(())
}
fn hover(f: &mut Fixture) -> Result<()> {
    f.key(&["-k", "Escape"])?;
    exported_open(f)?;
    let nested = wait("pointer submenu parent", || f.named("Nested"))?;
    f.point(&nested.reference)?;
    wait_true("physical hover opens child", || path(f, &[10, 14]))?;
    let deep = wait("pointer child row", || f.named("Deep Command"))?;
    f.point(&deep.reference)?;
    wait_true("pointer enters actual child card", || hovered(f, 141))?;
    require(
        path(f, &[10, 14])? && events(f)?.is_empty(),
        "Child hover dispatched or closed",
    )?;
    Ok(())
}
fn return_to_parent(f: &mut Fixture) -> Result<()> {
    let nested = wait("current parent delegate after child expansion", || {
        f.named("Nested")
    })?;
    f.point(&nested.reference)?;
    wait_true("pointer returns to parent row", || hovered(f, 14))?;
    require(
        path(f, &[10, 14])? && events(f)?.is_empty(),
        "Parent hover dispatched or closed",
    )?;
    f.key(&["-k", "Escape"])?;
    wait_true("pointer child dismisses one level", || path(f, &[10]))?;
    pause(600);
    let parent = state(f)?;
    crate::harness::save(&f.options.output.join("stationary-parent.json"), &parent)?;
    require(
        parent["exportPath"] == json!([10]) && parent["selection"]["id"] == 14,
        "Stationary pointer reopened dismissed submenu",
    )?;
    Ok(())
}
fn dismiss(f: &mut Fixture) -> Result<()> {
    f.call(
        "swaymsg",
        &["seat", "seat0", "cursor", "set", "1000", "700"],
    )?;
    f.pointer_command("m 0.5 0.5")?;
    wait_true("pointer departure clears dismissed-row suppression", || {
        Ok(state(f)?["hoverBlock"].is_null())
    })?;
    let nested = wait("fresh row after stationary dismissal", || f.named("Nested"))?;
    f.point(&nested.reference)?;
    wait_true("genuine pointer re-entry reopens submenu", || {
        path(f, &[10, 14])
    })?;
    Ok(())
}
fn stationary(f: &mut Fixture) -> Result<()> {
    f.key(&["-k", "Escape"])?;
    wait_true("re-entered submenu dismisses one level", || path(f, &[10]))?;
    pause(600);
    require(path(f, &[10])?, "Stationary pointer reopened child")?;
    f.key(&["-k", "Right"])?;
    wait_true("explicit keyboard reopens stationary parent", || {
        Ok(path(f, &[10, 14])? && selected(f, 141)?)
    })?;
    f.key(&["-k", "Escape"])?;
    wait_true("keyboard child dismissal", || path(f, &[10]))?;
    pause(600);
    require(path(f, &[10])?, "Keyboard child dismissal reopened")?;
    Ok(())
}
fn refocus(f: &mut Fixture) -> Result<()> {
    f.pointer_command("p")?;
    f.pointer_command("r")?;
    wait_true("explicit stationary pointer click reopens parent", || {
        path(f, &[10, 14])
    })?;
    f.key(&["-k", "Escape"])?;
    wait_true("clicked child dismissal", || path(f, &[10]))?;
    pause(600);
    require(
        path(f, &[10])? && events(f)?.is_empty(),
        "Clicked child reopened or dispatched",
    )?;
    f.key(&["-k", "Escape"])?;
    wait_true("pointer parent dismisses", || path(f, &[]))?;
    Ok(())
}
fn focus(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let before = exporter_status(f)?["keys"]
        .as_array()
        .ok_or("No key list")?
        .len();
    f.key(&["-k", "k"])?;
    wait_true("pointer submenu returns original native focus", || {
        Ok(exporter_status(f)?["keys"]
            .as_array()
            .is_some_and(|keys| keys.len() == before + 1))
    })?;
    checks.push("Physical submenu hover, child entry and parent return preserve hierarchy without dispatch and restore \
        native focus");
    Ok(())
}
pub(super) fn run(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    stale(f, checks)?;
    press(f, checks)?;
    hover(f)?;
    return_to_parent(f)?;
    dismiss(f)?;
    stationary(f)?;
    refocus(f)?;
    focus(f, checks)?;
    Ok(())
}
