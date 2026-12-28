use super::*;
pub(super) fn cancel(fixture: &Fixture, first: &Path) -> Result<()> {
    fixture.prepare("selected", first)?;
    wait("selected confirmation", || {
        Ok((!fixture.state()?["confirmation"].is_null()).then_some(()))
    })?;
    wait("Cancel default focus", || {
        Ok((fixture.state()?["focus"] == "trash-cancel").then_some(()))
    })?;
    fixture.key(&["-k", "Return"])?;
    wait("Return dismissed", || {
        Ok(fixture.state()?["confirmation"].is_null().then_some(()))
    })?;
    require(first.exists(), "Default Return deleted item")?;
    Ok(())
}
pub(super) fn escape(fixture: &Fixture, first: &Path) -> Result<()> {
    fixture.prepare("selected", first)?;
    wait("selected confirmation", || {
        Ok((!fixture.state()?["confirmation"].is_null()).then_some(()))
    })?;
    fixture.key(&["-k", "Escape"])?;
    wait("Escape dismissed", || {
        Ok(fixture.state()?["confirmation"].is_null().then_some(()))
    })?;
    require(first.exists(), "Escape deleted item")?;
    Ok(())
}
pub(super) fn prepare_empty(fixture: &Fixture, trash: &Path, home: &Path) -> Result<PathBuf> {
    fixture.prepare("empty", Path::new(""))?;
    wait("empty Trash confirmation", || {
        Ok((!fixture.state()?["confirmation"].is_null()).then_some(()))
    })?;
    let late = trash_item(trash, home, "Later.txt")?;
    call(
        "grim",
        &[fixture
            .out
            .join("confirmation-150-percent.png")
            .to_str()
            .ok_or("Image path invalid")?],
        &fixture.envs,
    )?;
    Ok(late)
}
pub(super) fn empty(
    fixture: &Fixture,
    children: &mut Children,
    pointer: usize,
    first: &Path,
    second: &Path,
    late: &Path,
) -> Result<()> {
    fixture.click("trash-confirm", children, pointer)?;
    wait("captured empty completed", || {
        let state = fixture.state()?;
        Ok((state["busy"] == false
            && last_operation(&state).is_some_and(|operation| operation["state"] == "complete"))
        .then_some(()))
    })?;
    require(
        !first.exists() && !second.exists() && late.exists(),
        "Empty Trash removed a late arrival or kept captured items",
    )?;
    Ok(())
}
pub(super) fn select(fixture: &Fixture, late: &Path) -> Result<()> {
    fixture.ipc("closeResults", &[])?;
    fixture.ipc("refresh", &[])?;
    wait("remaining Trash row", || {
        let state = fixture.state()?;
        Ok(
            (state["ready"] == true
                && state["rows"].as_array().is_some_and(|rows| rows.len() == 1))
            .then_some(()),
        )
    })?;
    fixture.prepare("selected", late)?;
    wait("late item confirmation", || {
        Ok((!fixture.state()?["confirmation"].is_null()).then_some(()))
    })?;
    Ok(())
}
pub(super) fn replace(
    fixture: &Fixture,
    children: &mut Children,
    pointer: usize,
    late: &Path,
) -> Result<()> {
    let retired = late.with_file_name("retired.txt");
    fs::rename(late, &retired)?;
    fs::write(late, "replacement")?;
    fixture.click("trash-confirm", children, pointer)?;
    wait("partial operation", || {
        let state = fixture.state()?;
        Ok((state["busy"] == false
            && last_operation(&state).is_some_and(|operation| operation["state"] == "partial"))
        .then_some(()))
    })?;
    require(
        fs::read_to_string(late)? == "replacement" && retired.exists(),
        "Replaced Trash path was deleted",
    )?;
    Ok(())
}
