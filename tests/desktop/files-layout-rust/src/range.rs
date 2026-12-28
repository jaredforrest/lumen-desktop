use super::*;

pub(super) fn anchored(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    mode: &str,
) -> Result<()> {
    let box_geometry = fixture.box_geometry()?;
    fixture.point(&box_geometry["row"], children, pointer)?;
    fixture.button(children, pointer, "p")?;
    fixture.button(children, pointer, "r")?;
    let ordered = fixture.state()?["rowPaths"]
        .as_array()
        .ok_or("File rows missing")?
        .clone();
    let index = ordered
        .iter()
        .position(|v| v == &box_geometry["path"])
        .ok_or("Captured row missing")?;
    let step = box_geometry["step"].as_u64().ok_or("Grid step missing")? as usize;
    let next_index = (index + step).min(ordered.len() - 1);
    fixture
        .0
        .key(&["-M", "shift", "-k", "Down", "-m", "shift"])?;
    fixture.wait("shift range", |v| v["current"] == ordered[next_index])?;
    require(
        fixture.state()?["selection"] == json!(ordered[index..=next_index]),
        "Shift Arrow selected wrong anchored range",
    )?;
    fixture.record(
        checks,
        format!("{mode}: physical Shift+Arrow selects exact anchored range after resort"),
    )?;
    fixture.0.screenshot(&format!("selection-{mode}.png"))?;
    Ok(())
}

pub(super) fn wheel(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    mode: &str,
) -> Result<()> {
    let box_geometry = fixture.box_geometry()?;
    let before = fixture.state()?["selection"].clone();
    fixture.begin(&box_geometry, children, pointer)?;
    fixture.button(children, pointer, "w 1")?;
    fixture.wait("wheel cancellation", |v| v["pending"] == false)?;
    fixture.button(children, pointer, "r")?;
    let state = fixture.state()?;
    require(
        state["selection"] == before && state["preview"].is_null(),
        "Wheel committed band preview",
    )?;
    fixture.record(
        checks,
        format!("{mode}: physical wheel cancels held viewport preview"),
    )?;
    Ok(())
}

pub(super) fn focus_loss(
    fixture: &SelectionFixture,
    children: &mut Children,
    pointer: usize,
) -> Result<()> {
    let box_geometry = fixture.box_geometry()?;
    let before = fixture.state()?["selection"].clone();
    fixture.begin(&box_geometry, children, pointer)?;
    fixture.ipc("showBystander", &["true"])?;
    let other = wait("selection bystander", || {
        fixture.tree_node_named("Selection bystander")
    })?;
    fixture.focus_window(&other)?;
    fixture.wait("focus transfer cancellation", |v| {
        v["pending"] == false && v["filesActive"] == false
    })?;
    fixture.button(children, pointer, "r")?;
    let state = fixture.state()?;
    require(
        state["selection"] == before && state["preview"].is_null(),
        "Focus transfer committed band preview",
    )?;
    Ok(())
}

pub(super) fn refocus(
    fixture: &SelectionFixture,
    checks: &mut Vec<String>,
    files_window: &Value,
    mode: &str,
) -> Result<()> {
    fixture.ipc("showBystander", &["false"])?;
    fixture.focus_window(files_window)?;
    fixture.wait("Files refocus", |v| v["filesActive"] == true)?;
    fixture.record(
        checks,
        format!("{mode}: actual focus transfer cancels without stealing focus or committing"),
    )?;
    Ok(())
}
