use super::*;

pub(super) fn reorder(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    let first = fixture.point("document-tab-first", 0.5, 0.5)?;
    let third = fixture.point("document-tab-third", 0.5, 0.5)?;
    fixture.drag(children, pointer, third, (first.0 - third.0, 0.0), false)?;
    wait("tab reorder", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| {
                tab_ids(v).ok() == Some(vec!["third".into(), "first".into(), "second".into()])
            })
            .map(|_| ()))
    })?;
    fixture.invariant()?;
    checks.push("Real tab drag reorders stable identity without changing active content");
    Ok(())
}

pub(super) fn cancel(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    let before = tab_ids(&fixture.state()?)?;
    let pos = fixture.point("document-tab-third", 0.5, 0.5)?;
    fixture.drag(children, pointer, pos, (90.0, 0.0), true)?;
    require(
        tab_ids(&fixture.state()?)? == before,
        "Escape committed tab drag",
    )?;
    fixture.invariant()?;
    checks.push("Escape cancels tab drag even with further motion before release");
    let pos = fixture.point("document-tab-third", 0.5, 0.5)?;
    fixture.drag(children, pointer, pos, (0.0, 80.0), false)?;
    require(
        tab_ids(&fixture.state()?)? == before,
        "Outside release reordered tabs",
    )?;
    fixture.invariant()?;
    checks.push("Release outside tab drop region cancels without navigation");
    Ok(())
}

pub(super) fn keyboard(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    let pos = fixture.point("document-tab-first", 0.4, 0.5)?;
    fixture.click(children, pointer, pos)?;
    fixture.key(&[
        "-M", "ctrl", "-M", "shift", "-k", "Right", "-m", "shift", "-m", "ctrl",
    ])?;
    wait("keyboard tab reorder", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| {
                tab_ids(v).ok() == Some(vec!["third".into(), "second".into(), "first".into()])
            })
            .map(|_| ()))
    })?;
    fixture.invariant()?;
    checks.push("Keyboard tab reorder retains active identity, history and selection");
    Ok(())
}

pub(super) fn narrow(fixture: &Fixture, checks: &mut Vec<&'static str>) -> Result<Value> {
    let node = fixture.window()?;
    fixture.resize(&node["id"], 480, 600)?;
    wait("narrow window", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["width"] == 480)
            .map(|_| ()))
    })?;
    let close: Value =
        serde_json::from_str(&fixture.ipc("geometry", &["document-tab-close-first"])?)?;
    require(
        close["x"].as_f64().unwrap_or(-1.0)
            >= fixture.state()?["sidebarWidth"].as_f64().unwrap_or(9999.0)
            && close["x"].as_f64().unwrap_or(9999.0) + close["width"].as_f64().unwrap_or(9999.0)
                <= 450.0,
        "Narrow tab close target clipped",
    )?;
    fixture.screenshot("files-narrow-tabs.png")?;
    fixture.invariant()?;
    checks.push("Narrow tab strip keeps active tab close target visible without shrinking targets");
    Ok(node)
}

pub(super) fn close_inactive(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
    node: &Value,
) -> Result<()> {
    fixture.resize(&node["id"], 900, 600)?;
    wait("wide window", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["width"] == 900)
            .map(|_| ()))
    })?;
    let pos = fixture.point("document-tab-close-second", 0.5, 0.5)?;
    fixture.click(children, pointer, pos)?;
    wait("close inactive tab", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["tabs"].as_array().is_some_and(|a| a.len() == 2))
            .map(|_| ()))
    })?;
    fixture.invariant()?;
    checks.push("Closing an inactive tab does not navigate or lose active selection");
    Ok(())
}

pub(super) fn close_active(fixture: &Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    fixture.key(&["-M", "ctrl", "-k", "w", "-m", "ctrl"])?;
    wait("close active tab", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["activeId"] == "third" && v["ready"] == true)
            .map(|_| ()))
    })?;
    let value = fixture.state()?;
    let first = &fixture.folders["First"];
    let third = &fixture.folders["Third"];
    let history = value["history"]
        .as_array()
        .ok_or("History missing")?
        .iter()
        .map(|v| v.as_str().or_else(|| v["path"].as_str()).unwrap_or(""))
        .collect::<Vec<_>>();
    require(
        value["path"] == *third
            && history == vec![first.as_str(), third.as_str()]
            && value["historyIndex"] == 1
            && value["selection"] == json!([format!("{third}/selected.txt")]),
        &format!("Tab history changed: {value}"),
    )?;
    checks.push("Closing active tab restores exact destination history and selected identity");
    Ok(())
}

pub(super) fn exercise(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    tabs::reorder(fixture, children, checks, pointer)?;
    tabs::cancel(fixture, children, checks, pointer)?;
    tabs::keyboard(fixture, children, checks, pointer)?;
    let node = tabs::narrow(fixture, checks)?;
    tabs::close_inactive(fixture, children, checks, pointer, &node)?;
    tabs::close_active(fixture, checks)?;
    Ok(())
}
