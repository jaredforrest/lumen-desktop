use super::*;

pub(super) fn initial(f: &mut Fixture) -> Result<()> {
    f.start()?;
    f.move_to(500.0, 300.0)?;
    save(
        &f.options.output.join("desktop-state.json"),
        &json!({"state":f.state()?,"tree":f.tree()?,"outputs":f.outputs()?}),
    )?;
    require(
        all_bars(&f.state()?, |r| visible_zone(r, true, 28)),
        "Desktop menu did not reserve both outputs",
    )?;
    f.painted("desktop.png", [true, true])?;
    Ok(())
}

pub(super) fn legacy(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.preference("always", true)?;
    wait_true("legacy always", || {
        Ok(all_bars(&f.state()?, |r| visible_zone(r, true, 28)))
    })?;
    checks.push("Legacy automatic startup and always live snapshots migrate without warnings or competing fields");
    f.preference("fullscreen", false)?;
    f.move_to(500.0, 300.0)?;
    wait_true("desktop hidden", || {
        Ok(all_bars(&f.state()?, |r| visible_zone(r, false, 0)))
    })?;
    f.desktop_painted("desktop-hidden.png", [false, false])?;
    Ok(())
}

pub(super) fn mouse(f: &mut Fixture) -> Result<()> {
    f.move_to(300.0, 0.0)?;
    wait_true("desktop local reveal", || {
        Ok(f.row("HEADLESS-1")?["visible"] == true && f.row("HEADLESS-2")?["visible"] == false)
    })?;
    f.desktop_painted("desktop-local-reveal.png", [true, false])?;
    f.click(34.0, 14.0)?;
    wait_true("desktop pointer menu", || {
        Ok(f.row("HEADLESS-1")?["menu"] == "Desktop")
    })?;
    f.key(&["-k", "Escape"])?;
    f.move_to(500.0, 300.0)?;
    wait_true("desktop leave", || {
        Ok(all_bars(&f.state()?, |r| r["visible"] == false))
    })?;
    Ok(())
}

pub(super) fn keyboard(f: &mut Fixture) -> Result<()> {
    f.key(&["-M", "logo", "-k", "m", "-m", "logo"])?;
    wait_true("desktop keyboard menu", || {
        Ok(f.row("HEADLESS-1")?["menu"] == "Desktop")
    })?;
    f.key(&["-k", "Escape"])?;
    wait_true("desktop keyboard close", || {
        Ok(f.row("HEADLESS-1")?["visible"] == false)
    })?;
    Ok(())
}

pub(super) fn client(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.focus(f.id()?)?;
    let rect = f.native()?["rect"].clone();
    let before = f.observed()?;
    f.click(
        rect["x"].as_f64().ok_or("Client x")? + rect["width"].as_f64().ok_or("Client width")? / 2.0,
        rect["y"].as_f64().ok_or("Client y")?
            + rect["height"].as_f64().ok_or("Client height")? / 2.0,
    )?;
    f.key(&["-k", "k"])?;
    wait_true("desktop client key", || {
        Ok(counts_plus(&before, &f.observed()?, "keys"))
    })?;
    require(
        counts_plus(&before, &f.observed()?, "clicks"),
        "Desktop client click lost",
    )?;
    checks.push(
        "Desktop autohide removes reserved space; output-local pointer and keyboard menus return exact client input");
    Ok(())
}

pub(super) fn switch_hide(f: &mut Fixture) -> Result<()> {
    f.preference("auto_hide", false)?;
    f.move_to(500.0, 300.0)?;
    wait_true("auto hide", || {
        Ok(all_bars(&f.state()?, |r| {
            r["autoHide"] == true && r["visible"] == false
        }))
    })?;
    f.preference("always", false)?;
    wait_true("live always", || {
        Ok(all_bars(&f.state()?, |r| visible_zone(r, true, 28)))
    })?;
    f.desktop_painted("desktop-live-always.png", [true, true])?;
    Ok(())
}

pub(super) fn restore(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.preference("desktop", false)?;
    wait_true("live desktop", || {
        Ok(all_bars(&f.state()?, |r| visible_zone(r, true, 28)))
    })?;
    checks.push("Live canonical desktop/always/auto_hide choices have one visibility authority on both outputs");
    Ok(())
}
