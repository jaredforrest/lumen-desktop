use super::*;

pub(super) fn local(f: &mut Fixture, id: i64) -> Result<()> {
    f.fullscreen(id, &["disable"])?;
    f.fullscreen(id, &["enable"])?;
    wait_true("restore local mode", || {
        Ok(f.row("HEADLESS-1")?["fullscreen"] == true
            && f.row("HEADLESS-2")?["fullscreen"] == false)
    })?;
    Ok(())
}

pub(super) fn remove(f: &mut Fixture, id: i64) -> Result<()> {
    f.move_to(400.0, 200.0)?;
    f.call("swaymsg", &["output", "HEADLESS-1", "disable"])?;
    wait_true("migrate output", || {
        Ok(f.state()?["bars"].as_array().is_some_and(|v| v.len() == 1)
            && f.state()?["outputs"].get("HEADLESS-1").is_none()
            && f.row("HEADLESS-2")?["fullscreen"] == true)
    })?;
    require(
        f.native()?["fullscreen_mode"] == 1 && f.native()?["id"] == id,
        "Client identity changed on output removal",
    )?;
    Ok(())
}

pub(super) fn position(f: &mut Fixture) -> Result<(f64, f64)> {
    let outputs = f.outputs()?;
    let remaining = outputs
        .as_array()
        .ok_or("Outputs list")?
        .iter()
        .find(|output| output["name"] == "HEADLESS-2")
        .ok_or("Missing remaining output")?["rect"]
        .clone();
    let rx = remaining["x"].as_f64().ok_or("Remaining x")?;
    let ry = remaining["y"].as_f64().ok_or("Remaining y")?;
    Ok((rx, ry))
}

pub(super) fn reveal(f: &mut Fixture, rx: f64, ry: f64) -> Result<()> {
    f.move_to(rx + 300.0, ry)?;
    wait_true("migrated reveal", || {
        Ok(f.row("HEADLESS-2")?["visible"] == true)
    })?;
    wait_true("migrated menu paint", || {
        f.screenshot("migrated-menu.png", Some("HEADLESS-2"))?;
        let pixel = f.pixel("migrated-menu.png", 300, 10)?;
        let lo = *pixel.iter().min().unwrap();
        let hi = *pixel.iter().max().unwrap();
        Ok(lo > 20 && hi < 120 && hi - lo < 25)
    })?;
    Ok(())
}

pub(super) fn dismiss(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    rx: f64,
    ry: f64,
) -> Result<()> {
    f.click(rx + 34.0, ry + 14.0)?;
    save(
        &f.options.output.join("removal-click.json"),
        &json!({"state":f.state()?,"client":f.observed()?,"outputs":f.outputs()?,
                "seats":serde_json::from_str::<Value>(&f.call("swaymsg",&["-r","-t","get_seats"])?)?}),
    )?;
    wait_true("migrated pointer menu", || {
        Ok(f.row("HEADLESS-2")?["menu"] == "Desktop")
    })?;
    f.key(&["-k", "Escape"])?;
    f.move_to(rx + 300.0, ry + 200.0)?;
    wait_true("migrated menu leave", || {
        Ok(f.row("HEADLESS-2")?["visible"] == false)
    })?;
    checks.push("Removing the fullscreen output migrates the same client and its local reveal/menu behavior without \
        orphaned chrome");
    Ok(())
}

pub(super) fn leave(f: &mut Fixture, id: i64) -> Result<()> {
    f.fullscreen(id, &["disable"])?;
    wait_true("leave fullscreen", || {
        Ok(f.row("HEADLESS-2")?["fullscreen"] == false && f.row("HEADLESS-2")?["visible"] == true)
    })?;
    require(
        f.row("HEADLESS-2")?["zone"] == 28,
        "Remaining desktop work area missing",
    )?;
    Ok(())
}

pub(super) fn exit_button(f: &mut Fixture, id: i64, rx: f64, ry: f64) -> Result<Value> {
    f.fullscreen(id, &["enable"])?;
    f.move_to(rx + 300.0, ry)?;
    wait_true("visible fullscreen exit", || {
        let row = f.row("HEADLESS-2")?;
        Ok(row["visible"] == true && row["exit"]["visible"] == true)
    })?;
    let exit = f.row("HEADLESS-2")?["exit"].clone();
    Ok(exit)
}

pub(super) fn click_exit(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    exit: &Value,
) -> Result<()> {
    f.screenshot("fullscreen-exit-visible.png", Some("HEADLESS-2"))?;
    f.click(
        exit["x"].as_f64().ok_or("Exit x missing")?,
        exit["y"].as_f64().ok_or("Exit y missing")?,
    )?;
    wait_true("pointer exits fullscreen", || {
        Ok(f.native()?["fullscreen_mode"] == 0 && f.row("HEADLESS-2")?["exit"]["visible"] == false)
    })?;
    checks.push(
        "Revealed menu bar offers a labelled pointer exit that returns the same fullscreen client to its desktop");
    Ok(())
}

pub(super) fn results(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let log = fs::read_to_string(f.options.output.join("shell.log"))?;
    for marker in [
        "WARN scene:",
        "ReferenceError:",
        "TypeError:",
        "Binding loop",
        "Failed to load configuration",
        "Cannot assign",
    ] {
        require(!log.contains(marker), format!("Shell diagnostic {marker}"))?;
    }
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":checks,"final":f.state()?,"client":f.observed()?,"scope":"Actual private \
            fullscreen native client, production menu/provider, two outputs and physical pointer/keyboard"}),
    )?;
    println!("PASS native fullscreen menu policy");
    Ok(())
}
