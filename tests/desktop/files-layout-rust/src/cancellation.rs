use super::*;

pub(super) fn lock(
    options: &Options,
    fixture: &SelectionFixture,
    children: &mut Children,
    pointer: usize,
    mode: &str,
) -> Result<usize> {
    let box_geometry = fixture.box_geometry()?;
    let before = fixture.state()?["selection"].clone();
    fixture.begin(&box_geometry, children, pointer)?;
    let locker = children.launch(
        options
            .lock_client
            .as_ref()
            .ok_or("Lock client missing")?
            .to_str()
            .ok_or("Lock path invalid")?,
        &[],
        &fixture.0.envs,
        &fixture.0.out.join(format!("lock-{mode}.log")),
        true,
    )?;
    fixture.wait("session lock cancellation", |v| {
        v["lock"] == json!({"known":true,"locked":true}) && v["pending"] == false
    })?;
    let state = fixture.state()?;
    require(
        state["selection"] == before && state["preview"].is_null(),
        "Session lock committed band preview",
    )?;
    fixture.button(children, pointer, "r")?;
    Ok(locker)
}

pub(super) fn unlock(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    files_window: &Value,
    mode: &str,
    locker: usize,
) -> Result<()> {
    let stdin = children.0[locker]
        .stdin
        .as_mut()
        .ok_or("Lock stdin missing")?;
    stdin.write_all(b"u\n")?;
    stdin.flush()?;
    wait("lock client exit", || {
        Ok(children.0[locker]
            .try_wait()?
            .map(|status| status.success())
            .filter(|ok| *ok))
    })?;
    fixture.wait("session unlocked", |v| v["permitted"] == true)?;
    fixture.focus_window(files_window)?;
    fixture.wait("Files active after unlock", |v| v["filesActive"] == true)?;
    fixture.record(checks,
        format!("{mode}: actual native session lock invalidates held selection and restores usable state after unlock"))
        ?;
    Ok(())
}

pub(super) fn file_drag(
    fixture: &SelectionFixture,
    children: &mut Children,
    pointer: usize,
) -> Result<()> {
    let box_geometry = fixture.box_geometry()?;
    fixture.point(&box_geometry["row"], children, pointer)?;
    fixture.button(children, pointer, "p")?;
    let row = &box_geometry["row"];
    let x = row["x"].as_f64().ok_or("Row x missing")?;
    let y = row["y"].as_f64().ok_or("Row y missing")?;
    fixture.point(&json!({"x":x+20.0,"y":y+20.0}), children, pointer)?;
    fixture.point(&json!({"x":x+40.0,"y":y+40.0}), children, pointer)?;
    wait("native file drag", || {
        Ok(fixture.drag_active()?.then_some(()))
    })?;
    require(
        fixture.state()?["pending"] == false,
        "Native file drag started band selection",
    )?;
    Ok(())
}

pub(super) fn cancel_drag(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    mode: &str,
) -> Result<()> {
    fixture.0.key(&["-k", "Escape"])?;
    fixture.button(children, pointer, "r")?;
    wait("file drag canceled", || {
        Ok((!fixture.drag_active()?).then_some(()))
    })?;
    fixture.record(
        checks,
        format!("{mode}: actual delegate drag starts native offer rather than a selection band"),
    )?;
    Ok(())
}
