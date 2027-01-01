use super::*;

pub(super) fn toggle(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    let pos = fixture.point("files-sidebar-favourites", 0.4, 0.5)?;
    fixture.click(children, pointer, pos)?;
    wait("sidebar collapse", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| {
                v["collapsed"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x == "favourites"))
            })
            .map(|_| ()))
    })?;
    fixture.invariant()?;
    fixture.key(&["-k", "space"])?;
    wait("sidebar expand", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| {
                v["collapsed"]
                    .as_array()
                    .is_some_and(|a| !a.iter().any(|x| x == "favourites"))
            })
            .map(|_| ()))
    })?;
    fixture.invariant()?;
    checks
        .push("Pointer disclosure and keyboard expansion preserve current route and selected file");
    Ok(())
}

pub(super) fn resize(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    let width = fixture.state()?["sidebarWidth"]
        .as_f64()
        .ok_or("Sidebar width missing")?;
    let pos = fixture.point("files-sidebar-resize", 0.5, 0.5)?;
    fixture.drag(children, pointer, pos, (90.0, 0.0), false)?;
    wait("pointer resize", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["savedWidth"].as_f64().is_some_and(|n| n >= width + 85.0))
            .map(|_| ()))
    })?;
    fixture.invariant()?;
    let saved = fixture.state()?["savedWidth"]
        .as_f64()
        .ok_or("Saved width missing")?;
    fixture.key(&["-k", "Right"])?;
    wait("keyboard resize", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| {
                v["savedWidth"]
                    .as_f64()
                    .is_some_and(|n| (n - saved - 10.0).abs() < 0.1)
            })
            .map(|_| ()))
    })?;
    fixture.invariant()?;
    checks.push("Pointer and keyboard resize are distinct from file/sidebar selection");
    Ok(())
}

pub(super) fn escape(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<f64> {
    let saved = fixture.state()?["savedWidth"]
        .as_f64()
        .ok_or("Saved width missing")?;
    let pos = fixture.point("files-sidebar-resize", 0.5, 0.5)?;
    fixture.drag(children, pointer, pos, (40.0, 0.0), true)?;
    require(
        fixture.state()?["savedWidth"].as_f64() == Some(saved),
        "Escape committed sidebar resize",
    )?;
    fixture.invariant()?;
    checks.push("Escape cancels a held sidebar resize without committing");
    Ok(saved)
}

pub(super) fn narrow(
    fixture: &Fixture,
    checks: &mut Vec<&'static str>,
    saved: f64,
) -> Result<(Value, Value)> {
    let node = fixture.window()?;
    fixture.resize(&node["id"], 480, 600)?;
    wait("final narrow window", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["width"] == 480)
            .map(|_| ()))
    })?;
    let value = fixture.state()?;
    require(
        value["sidebarWidth"].as_f64().is_some_and(|n| n <= 180.0)
            && value["width"].as_f64().unwrap_or(0.0)
                - value["sidebarWidth"].as_f64().unwrap_or(9999.0)
                >= 300.0
            && value["savedWidth"].as_f64() == Some(saved),
        "Narrow sidebar changed saved preference",
    )?;
    checks.push("Actual 480px window bounds sidebar without overwriting wider saved preference");
    Ok((node, value))
}

pub(super) fn verify_paint(fixture: &Fixture, node: &Value) -> Result<()> {
    fixture.screenshot("files-narrow.png")?;
    require(
        screenshot_has_content(&fixture.out.join("files-narrow.png"), &node["rect"])?,
        "Blank file interior",
    )?;
    Ok(())
}
