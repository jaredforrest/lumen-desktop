use super::*;

pub(super) fn open(fixture: &SelectionFixture, mode: &str) -> Result<Value> {
    fixture.ipc("mode", &[mode])?;
    let box_geometry = fixture.box_geometry()?;
    require(
        box_geometry["populated"] == true,
        &format!("{mode} viewport not populated: {box_geometry}"),
    )?;
    fs::write(
        fixture.0.out.join(format!("geometry-{mode}.json")),
        serde_json::to_vec_pretty(&box_geometry)?,
    )?;
    Ok(box_geometry)
}

pub(super) fn commit(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    (mode, box_geometry): (&str, &Value),
) -> Result<()> {
    let before = fixture.state()?["selection"].clone();
    fixture.begin(box_geometry, children, pointer)?;
    let state = fixture.state()?;
    require(
        state["selection"] == before && state["preview"].as_array().is_some_and(|v| !v.is_empty()),
        "Band preview wrote selection early",
    )?;
    fixture.button(children, pointer, "r")?;
    fixture.wait("selection band committed", |v| {
        v["pending"] == false
            && v["selection"]
                .as_array()
                .is_some_and(|a| a.contains(&box_geometry["path"]))
    })?;
    fixture.record(
        checks,
        format!(
            "{mode}: actual blank gutter starts preview without writes; release selects exact row"
        ),
    )?;
    Ok(())
}

pub(super) fn escape(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    (mode, box_geometry): (&str, &Value),
) -> Result<()> {
    let before = fixture.state()?["selection"].clone();
    fixture.begin(box_geometry, children, pointer)?;
    fixture.0.key(&["-k", "Escape"])?;
    fixture.button(children, pointer, "r")?;
    let state = fixture.state()?;
    require(
        state["pending"] == false && state["selection"] == before && state["preview"].is_null(),
        "Escape committed band selection",
    )?;
    fixture.record(
        checks,
        format!("{mode}: physical Escape cancels without committing preview"),
    )?;
    Ok(())
}

pub(super) fn control(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    (mode, box_geometry): (&str, &Value),
) -> Result<()> {
    fixture.0.key(&["-M", "ctrl"])?;
    fixture.begin(box_geometry, children, pointer)?;
    fixture.button(children, pointer, "r")?;
    fixture.0.key(&["-m", "ctrl"])?;
    fixture.wait("control band", |v| v["pending"] == false)?;
    require(
        !fixture.state()?["selection"]
            .as_array()
            .is_some_and(|a| a.contains(&box_geometry["path"])),
        "Control band did not toggle captured membership",
    )?;
    fixture.record(
        checks,
        format!("{mode}: physical Control band toggles captured membership"),
    )?;
    Ok(())
}

pub(super) fn shift(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    (mode, box_geometry): (&str, &Value),
) -> Result<()> {
    fixture.0.key(&["-M", "shift"])?;
    fixture.begin(box_geometry, children, pointer)?;
    fixture.button(children, pointer, "r")?;
    fixture.0.key(&["-m", "shift"])?;
    fixture.wait("shift band", |v| {
        v["pending"] == false
            && v["selection"]
                .as_array()
                .is_some_and(|a| a.contains(&box_geometry["path"]))
    })?;
    fixture.record(
        checks,
        format!("{mode}: physical Shift band adds exact captured membership"),
    )?;
    Ok(())
}

pub(super) fn delegate(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    (mode, box_geometry): (&str, &Value),
) -> Result<()> {
    fixture.point(&box_geometry["row"], children, pointer)?;
    fixture.button(children, pointer, "p")?;
    fixture.button(children, pointer, "r")?;
    fixture.wait("delegate pointer selection", |v| {
        v["selection"] == json!([box_geometry["path"]])
    })?;
    fixture.record(
        checks,
        format!("{mode}: ordinary delegate pointer selection remains available"),
    )?;
    Ok(())
}

pub(super) fn sort(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    (mode, box_geometry): (&str, &Value),
) -> Result<()> {
    let before = fixture.state()?["selection"].clone();
    fixture.begin(box_geometry, children, pointer)?;
    fixture.ipc("reverse", &[])?;
    fixture.wait("resort cancellation", |v| {
        v["pending"] == false && v["ready"] == true
    })?;
    fixture.button(children, pointer, "r")?;
    let state = fixture.state()?;
    require(
        state["selection"] == before && state["preview"].is_null(),
        "Resort changed held selection",
    )?;
    fixture.record(
        checks,
        format!("{mode}: actual resort cancels held geometry without selecting another object"),
    )?;
    Ok(())
}
