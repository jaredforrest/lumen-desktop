use super::*;
fn resize(f: &mut Fixture) -> Result<()> {
    f.call(
        "swaymsg",
        &["output", "HEADLESS-1", "resolution", "640x800"],
    )?;
    wait_true("narrow output overflows headings", || {
        let state = state(f)?;
        Ok(state["headingLayout"]["width"] == 640
            && state["headingLayout"]["visible"].as_i64().unwrap_or(0)
                < state["headingLayout"]["headings"].as_i64().unwrap_or(0))
    })?;
    Ok(())
}
fn narrow(f: &mut Fixture) -> Result<()> {
    exported_open(f)?;
    for id in std::iter::once(20).chain(30..38) {
        heading(f, id)?;
    }
    let layout: Value = serde_json::from_str(&globalmenu(f, "layout", &[])?)?;
    let card = layout
        .as_array()
        .and_then(|rows| rows.first())
        .ok_or("Overflow card missing")?;
    let x = card["x"].as_f64().ok_or("Overflow card x missing")?;
    let width = card["width"]
        .as_f64()
        .ok_or("Overflow card width missing")?;
    require(
        layout.as_array().is_some_and(|rows| rows.len() == 1)
            && x >= 0.
            && x <= 640. - width
            && state(f)?["hiddenAnchor"].as_f64().unwrap_or(0.) > 0.,
        "Overflow anchor is off screen",
    )?;
    Ok(())
}
fn open(f: &mut Fixture) -> Result<()> {
    f.call(
        "grim",
        &[f.options.output.join("overflow-menu.png").to_str().unwrap()],
    )?;
    f.key(&["-k", "Escape"])?;
    wait_true("native invocation context before pointer overflow", || {
        let state = state(f)?;
        Ok(state["active"] == state["bridge"]["appName"] && state["active"] != "")
    })?;
    let more = wait("actual overflow heading button", || {
        f.named("More menus and status controls")
    })?;
    f.point(&more.reference)?;
    f.pointer_command("p")?;
    f.pointer_command("r")?;
    wait_true("pointer overflow menu", || {
        Ok(state(f)?["menu"] == "Overflow")
    })?;
    Ok(())
}
fn revise(f: &mut Fixture) -> Result<()> {
    let hidden = wait("semantic overflow menu row", || {
        f.named("Additional Heading 8")
    })?;
    let revision = state(f)?["bridge"]["revision"]
        .as_u64()
        .ok_or("Missing revision")?;
    exporter_call(f, "Change", Some("revision"))?;
    wait_true("held overflow observes new exporter revision", || {
        Ok(state(f)?["latestBridge"]["revision"] == revision + 1)
    })?;
    require(
        action(f, &hidden.reference)?,
        "Stale overflow action declined",
    )?;
    wait_true("stale overflow activation cancels", || {
        let state = state(f)?;
        Ok(state["menu"] == "" && state["exportPath"] == json!([]))
    })?;
    require(events(f)?.is_empty(), "Stale overflow dispatched")?;
    Ok(())
}
fn reopen(f: &mut Fixture) -> Result<()> {
    f.call("swaymsg", &["[title=\"Menu Exporter Fixture\"]", "focus"])?;
    wait_true("fresh overflow invoking context", || {
        Ok(state(f)?["bridge"]["revision"] == exporter_status(f)?["revision"])
    })?;
    let more = wait("fresh overflow button", || {
        f.named("More menus and status controls")
    })?;
    f.point(&more.reference)?;
    f.pointer_command("p")?;
    f.pointer_command("r")?;
    wait_true("fresh pointer overflow", || {
        Ok(state(f)?["menu"] == "Overflow")
    })?;
    Ok(())
}
fn select(f: &mut Fixture) -> Result<()> {
    let hidden = wait("fresh semantic overflow row", || {
        f.named("Additional Heading 8")
    })?;
    require(
        action(f, &hidden.reference)?,
        "Fresh overflow action declined",
    )?;
    wait_true("captured pointer overflow transition", || path(f, &[37]))?;
    require(
        state(f)?["exportTarget"] == EXPORTER_WINDOW,
        "Overflow lost exporter target",
    )?;
    Ok(())
}
fn navigate(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    for _ in 0..10 {
        f.key(&["-k", "Left"])?;
    }
    wait_true("overflow child returns through heading ring", || {
        Ok(state(f)?["menu"] == "Application")
    })?;
    require(
        state(f)?["target"] == EXPORTER_WINDOW,
        "Overflow heading lost target",
    )?;
    f.key(&["-k", "Escape"])?;
    f.call(
        "swaymsg",
        &["output", "HEADLESS-1", "resolution", "1280x1000"],
    )?;
    wait_true("restore private output", || {
        Ok(state(f)?["headingLayout"]["width"] == 1280)
    })?;
    require(events(f)?.is_empty(), "Overflow travel dispatched")?;
    checks.push("Physical arrows reach enabled overflow headings on a narrow output with an actual on-screen anchor");
    Ok(())
}
pub(super) fn run(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    resize(f)?;
    narrow(f)?;
    open(f)?;
    revise(f)?;
    reopen(f)?;
    select(f)?;
    navigate(f, checks)?;
    Ok(())
}
