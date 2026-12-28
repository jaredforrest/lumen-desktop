use super::*;
pub(super) fn owner(driver: &Driver) -> Result<()> {
    let owner = wait("captured settings owner map", || driver.owner())?;
    let con_id = owner["id"].as_i64().ok_or("Owner id missing")?;
    driver.call("swaymsg", &[&format!("[con_id={con_id}]"), "focus"])?;
    wait("captured owner focused", || {
        Ok(driver.focused()?.then_some(()))
    })?;
    wait("production settings active", || {
        Ok((driver.state()?["visible"] == true && driver.state()?["active"] == true).then_some(()))
    })?;
    ensure(
        driver.state()?["zoomChoices"] == json!(["Fill", "Zoom", "Minimize", "Do nothing"]),
        "Installed zoom choices differ",
    )?;
    Ok(())
}
pub(super) fn titlebar(driver: &Driver) -> Result<()> {
    driver.query("Title bar double-click action")?;
    driver.key(&["-k", "Return"])?;
    wait("exact titlebar result focus", || {
        let v = driver.state()?;
        Ok(
            (v["control"] == "title-bar-double-click-action" && v["selected"]["focus"] == true)
                .then_some(()),
        )
    })?;
    Ok(())
}
pub(super) fn zoom(driver: &Driver, out: &Path) -> Result<()> {
    let selected = driver.state()?;
    ensure(
        selected["page"] == "Desktop & Dock"
            && selected["selected"]["y"].as_f64().unwrap_or(-1.) >= 0.
            && selected["selected"]["y"].as_f64().unwrap_or(0.)
                + selected["selected"]["h"].as_f64().unwrap_or(0.)
                <= selected["windowHeight"].as_f64().unwrap_or(0.),
        "Titlebar result not visible",
    )?;
    driver.call(
        env!("LUMEN_SETTINGS_SEARCH_GRIM"),
        &[&path_string(&out.join("titlebar-result.png"))],
    )?;
    driver.key(&["-k", "space", "-k", "Down", "-k", "Return"])?;
    wait("physical Zoom preference", || {
        Ok((driver.state()?["windowCalls"]
            == json!([{"key":"titlebarDoubleClick","value":"zoom"}]))
        .then_some(()))
    })?;
    Ok(())
}
pub(super) fn reduce(driver: &Driver) -> Result<()> {
    driver.query("Reduce")?;
    driver.key(&["-k", "Down"])?;
    wait("second result", || {
        Ok((driver.state()?["searchIndex"] == 1).then_some(()))
    })?;
    ensure(
        driver.state()?["results"][1]["control"] == "reduce-motion",
        "Wrong second result",
    )?;
    driver.key(&["-k", "Return"])?;
    wait("selected second control", || {
        let v = driver.state()?;
        Ok((v["control"] == "reduce-motion" && v["selected"]["focus"] == true).then_some(()))
    })?;
    Ok(())
}
pub(super) fn navigate(driver: &Driver) -> Result<()> {
    driver.chord("Left", "alt")?;
    wait("Back exact control", || {
        let v = driver.state()?;
        Ok(
            (v["control"] == "title-bar-double-click-action" && v["selected"]["focus"] == true)
                .then_some(()),
        )
    })?;
    Ok(())
}
pub(super) fn reopen(driver: &Driver) -> Result<i64> {
    driver.chord("w", "ctrl")?;
    wait("window close", || {
        Ok((driver.state()?["visible"] == false).then_some(()))
    })?;
    driver.ipc("reopen", &[])?;
    wait("reopen preserved control", || {
        let v = driver.state()?;
        Ok((v["visible"] == true
            && v["control"] == "title-bar-double-click-action"
            && v["selected"]["focus"] == true)
            .then_some(()))
    })?;
    let con_id = wait("new mapped generation", || {
        Ok(driver
            .owner()?
            .filter(|n| n["focused"] == true)
            .and_then(|n| n["id"].as_i64()))
    })?;
    Ok(con_id)
}
pub(super) fn unmatched(driver: &Driver) -> Result<()> {
    driver.query("No such setting label")?;
    driver.key(&["-k", "Return"])?;
    ensure(
        driver.state()?["control"] == "title-bar-double-click-action",
        "Unmatched query retargeted control",
    )?;
    Ok(())
}
pub(super) fn hold(driver: &Driver, pointer: &mut Managed, con_id: i64) -> Result<()> {
    driver.query("Dock size")?;
    driver.point_result(pointer, con_id)?;
    pointer.write("p\n")?;
    driver.query("Reduce motion")?;
    pointer.write("r\n")?;
    ensure(
        driver.state()?["control"] == "title-bar-double-click-action",
        "Held press retargeted control",
    )?;
    Ok(())
}
pub(super) fn click(driver: &Driver, pointer: &mut Managed, con_id: i64) -> Result<()> {
    driver.query("Dock size")?;
    driver.point_result(pointer, con_id)?;
    pointer.write("p\nr\n")?;
    wait("fresh physical click", || {
        let v = driver.state()?;
        Ok((v["control"] == "dock-size" && v["selected"]["focus"] == true).then_some(()))
    })?;
    Ok(())
}
