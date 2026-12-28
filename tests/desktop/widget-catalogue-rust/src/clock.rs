use super::*;
pub(super) fn activate(f: &mut Fixture) -> Result<()> {
    f.ipc("capture", &[])?;
    let value = f.state()?;
    let clock = card(&value)?;
    f.click(
        number(&clock["x"])?.round() as i64 + 90,
        number(&clock["y"])?.round() as i64 + 70,
    )?;
    wait_true("clock activation", || Ok(f.state()?["activations"] == 1))?;
    Ok(())
}
pub(super) fn mask(f: &mut Fixture) -> Result<()> {
    f.click(20, 850)?;
    wait_true(
        "background mask click",
        || Ok(f.state()?["background"] == 1),
    )?;
    Ok(())
}
pub(super) fn cancel(f: &mut Fixture) -> Result<()> {
    drag(f)?;
    wait_true("held widget movement", || {
        Ok(card(&f.state()?)?["moving"] == true)
    })?;
    f.key(&["-k", "Escape"])?;
    f.pointer("r\n")?;
    wait_true("cancelled widget movement", || {
        Ok(card(&f.state()?)?["moving"] == false)
    })?;
    require(
        item(&f.state()?)?["positions"]
            .as_object()
            .is_some_and(|positions| positions.is_empty()),
        "Cancelled move persisted",
    )?;
    Ok(())
}
pub(super) fn commit(f: &mut Fixture) -> Result<()> {
    drag(f)?;
    f.pointer("r\n")?;
    wait_true("committed widget position", || {
        Ok(item(&f.state()?)?["positions"].get("HEADLESS-1").is_some())
    })?;
    let value = f.state()?;
    require(
        item(&value)?["positions"].get("HEADLESS-2").is_none() && value["same"] == true,
        "Widget movement changed other output or identity",
    )?;
    Ok(())
}
pub(super) fn keyboard(f: &mut Fixture) -> Result<()> {
    let original = item(&f.state()?)?["positions"]["HEADLESS-1"].clone();
    f.key(&["-k", "space", "-k", "Right", "-k", "Escape"])?;
    require(
        item(&f.state()?)?["positions"]["HEADLESS-1"] == original,
        "Keyboard Escape moved widget",
    )?;
    f.key(&["-k", "space", "-k", "Right", "-k", "Return"])?;
    wait_true("keyboard widget commit", || {
        Ok(number(&item(&f.state()?)?["positions"]["HEADLESS-1"]["x"])? > number(&original["x"])?)
    })?;
    Ok(())
}
fn drag(f: &mut Fixture) -> Result<()> {
    let value = f.state()?;
    let clock = card(&value)?;
    let start = (
        number(&clock["x"])? + number(&clock["width"])? - 25.0,
        number(&clock["y"])? + 14.0,
    );
    f.cursor(start.0.round() as i64, start.1.round() as i64)?;
    f.pointer("p\n")?;
    f.cursor(
        (start.0 + 100.0).round() as i64,
        (start.1 + 60.0).round() as i64,
    )?;
    Ok(())
}
