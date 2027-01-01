use super::*;

pub(super) fn fullscreen_only(f: &mut Fixture) -> Result<()> {
    f.preference("fullscreen", false)?;
    f.move_to(400.0, 200.0)?;
    wait_true("fullscreen-only", || {
        Ok(f.row("HEADLESS-1")?["visible"] == true
            && f.row("HEADLESS-1")?["autoHide"] == false
            && f.row("HEADLESS-2")?["visible"] == false)
    })?;
    f.desktop_painted("fullscreen-only-visible.png", [true, false])?;
    require(
        f.native()?["fullscreen_mode"] == 1,
        "Fullscreen-only changed client",
    )?;
    Ok(())
}

pub(super) fn always_hide(f: &mut Fixture) -> Result<()> {
    f.preference("auto_hide", false)?;
    wait_true("everywhere autohide", || {
        Ok(all_bars(&f.state()?, |r| {
            r["autoHide"] == true && r["visible"] == false
        }))
    })?;
    require(
        f.native()?["fullscreen_mode"] == 1,
        "Autohide changed client",
    )?;
    Ok(())
}

pub(super) fn desktop(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.preference("desktop", false)?;
    wait_true("desktop from fullscreen", || {
        Ok(f.row("HEADLESS-1")?["automatic"] == true
            && f.row("HEADLESS-1")?["visible"] == false
            && f.row("HEADLESS-2")?["visible"] == true)
    })?;
    checks.push("Fullscreen-only and everywhere-autohide modes independently respect the other desktop output");
    Ok(())
}

pub(super) fn always_show(f: &mut Fixture) -> Result<()> {
    f.preference("always", false)?;
    wait_true("always fullscreen", || {
        Ok(f.row("HEADLESS-1")?["automatic"] == false && f.row("HEADLESS-1")?["visible"] == true)
    })?;
    require(
        f.row("HEADLESS-1")?["zone"] == 0,
        "Fullscreen reserved desktop work area",
    )?;
    f.painted("always.png", [true, true])?;
    f.move_to(400.0, 200.0)?;
    pause(700);
    require(
        f.row("HEADLESS-1")?["visible"] == true && f.native()?["fullscreen_mode"] == 1,
        "Always policy changed fullscreen",
    )?;
    Ok(())
}

pub(super) fn automatic(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.preference("automatic", false)?;
    wait_true("live automatic", || {
        Ok(f.row("HEADLESS-1")?["automatic"] == true && f.row("HEADLESS-1")?["visible"] == false)
    })?;
    f.painted("live-automatic.png", [false, true])?;
    checks.push(
        "Live always/automatic presentation changes preserve fullscreen; fullscreen reserves no desktop work area");
    Ok(())
}

pub(super) fn global(f: &mut Fixture, id: i64) -> Result<()> {
    f.fullscreen(id, &["enable", "global"])?;
    wait_true("global fullscreen", || {
        Ok(f.native()?["fullscreen_mode"] == 2
            && f.state()?["outputs"]
                .as_object()
                .is_some_and(|outputs| outputs.values().all(|v| v == true)))
    })?;
    f.move_to(500.0, 200.0)?;
    wait_true("global hidden", || {
        Ok(all_bars(&f.state()?, |r| r["visible"] == false))
    })?;
    f.painted("global-hidden.png", [false, false])?;
    Ok(())
}

pub(super) fn other_output(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.move_to(1100.0, 0.0)?;
    wait_true("global secondary reveal", || {
        Ok(f.row("HEADLESS-2")?["visible"] == true)
    })?;
    f.painted("global-secondary-revealed.png", [false, true])?;
    f.click(834.0, 14.0)?;
    wait_true("global secondary menu", || {
        Ok(f.row("HEADLESS-2")?["menu"] == "Desktop")
    })?;
    f.key(&["-k", "Escape"])?;
    f.move_to(1100.0, 200.0)?;
    wait_true("global secondary leave", || {
        Ok(f.row("HEADLESS-2")?["visible"] == false)
    })?;
    require(f.native()?["fullscreen_mode"] == 2, "Global mode changed")?;
    checks.push(
        "Actual global fullscreen covers both outputs while secondary menu reveal/click/Escape preserves mode2");
    Ok(())
}
