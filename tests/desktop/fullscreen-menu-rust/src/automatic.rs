use super::*;

pub(super) fn fullscreen(f: &mut Fixture) -> Result<i64> {
    let id = f.id()?;
    f.focus(id)?;
    f.fullscreen(id, &["enable"])?;
    wait_true("automatic fullscreen", || {
        Ok(f.row("HEADLESS-1")?["automatic"] == true && f.row("HEADLESS-1")?["visible"] == false)
    })?;
    require(
        f.row("HEADLESS-2")?["visible"] == true && f.row("HEADLESS-2")?["fullscreen"] == false,
        "Secondary menu lost",
    )?;
    require(
        f.native()?["fullscreen_mode"] == 1,
        "Client did not enter local fullscreen",
    )?;
    f.painted("automatic-hidden.png", [false, true])?;
    Ok(id)
}

pub(super) fn forward(f: &mut Fixture) -> Result<()> {
    let before = f.observed()?;
    f.key(&["-k", "k"])?;
    wait_true("fullscreen client key", || {
        Ok(counts_plus(&before, &f.observed()?, "keys"))
    })?;
    f.click(400.0, 200.0)?;
    require(
        counts_plus(&before, &f.observed()?, "clicks"),
        "Fullscreen client click lost",
    )?;
    Ok(())
}

pub(super) fn reveal(f: &mut Fixture) -> Result<()> {
    f.move_to(300.0, 0.0)?;
    wait_true("automatic reveal", || {
        Ok(f.row("HEADLESS-1")?["visible"] == true)
    })?;
    f.painted("automatic-revealed.png", [true, true])?;
    require(
        f.native()?["fullscreen_mode"] == 1,
        "Fullscreen changed after reveal",
    )?;
    Ok(())
}

pub(super) fn dismiss(f: &mut Fixture) -> Result<()> {
    f.click(34.0, 14.0)?;
    wait_true("automatic pointer menu", || {
        Ok(f.row("HEADLESS-1")?["menu"] == "Desktop")
    })?;
    f.key(&["-k", "Escape"])?;
    wait_true("automatic menu close", || {
        Ok(f.row("HEADLESS-1")?["menu"] == "")
    })?;
    f.move_to(400.0, 200.0)?;
    wait_true("automatic leave", || {
        Ok(f.row("HEADLESS-1")?["visible"] == false)
    })?;
    f.painted("automatic-left.png", [false, true])?;
    Ok(())
}

pub(super) fn return_input(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    require(
        f.native()?["fullscreen_mode"] == 1,
        "Fullscreen changed after leave",
    )?;
    let before = f.observed()?;
    f.click(400.0, 200.0)?;
    f.key(&["-k", "k"])?;
    wait_true("return client input", || {
        Ok(counts_plus(&before, &f.observed()?, "keys"))
    })?;
    require(
        counts_plus(&before, &f.observed()?, "clicks"),
        "Client click not returned",
    )?;
    checks.push(
        "Automatic top-edge reveal, menu click, Escape and leave preserve fullscreen and restore exact app input");
    Ok(())
}

pub(super) fn keyboard(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.key(&["-M", "logo", "-k", "m", "-m", "logo"])?;
    wait_true("fullscreen keyboard menu", || {
        Ok(f.row("HEADLESS-1")?["menu"] == "Desktop" && f.row("HEADLESS-1")?["visible"] == true)
    })?;
    f.key(&["-k", "Escape"])?;
    wait_true("fullscreen keyboard close", || {
        Ok(f.row("HEADLESS-1")?["visible"] == false)
    })?;
    require(
        f.native()?["fullscreen_mode"] == 1,
        "Keyboard menu left fullscreen",
    )?;
    checks.push(
        "Physical keyboard route opens a hidden menu and Escape returns to the fullscreen client",
    );
    Ok(())
}
