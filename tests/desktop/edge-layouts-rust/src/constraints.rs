use super::*;

pub(super) fn launch(
    fixture: &mut Fixture<'_>,
    client_program: &std::path::Path,
    kind: &str,
) -> Result<(usize, Value)> {
    let client = fixture.children.launch(
        client_program,
        &[kind],
        &fixture.values,
        &fixture
            .options
            .output
            .join(format!("constraint-{kind}.log")),
        true,
    )?;
    fixture.cid = id(&wait(&format!("{kind} client window"), || {
        fixture.window()
    })?)?;
    fixture.ipc(&format!("[con_id={}] border normal 2", fixture.cid))?;
    let original = fixture.reset()?;
    require(
        i(&fixture.required()?["deco_rect"], "height")? > 0,
        "Constraint client titlebar missing",
    )?;
    Ok((client, original))
}

pub(super) fn fixed(fixture: &mut Fixture<'_>, original: &Value) -> Result<()> {
    fixture.at(f(original, "x")? + 60.0, f(original, "y")? + 16.0)?;
    fixture.button("p")?;
    fixture.release()?;
    require(
        fixture.outer_rect()? == *original && fixture.required()?["lumen_state"]["filled"] == false,
        "Fixed client changed on titlebar click",
    )?;
    Ok(())
}

pub(super) fn refusal(fixture: &mut Fixture<'_>, client: usize, command: &str) -> Result<()> {
    let before = fixture.required()?;
    let refusal = fixture.unavailable(command)?;
    let after = fixture.required()?;
    for field in [
        "id",
        "pid",
        "app_id",
        "foreign_toplevel_identifier",
        "rect",
        "window_rect",
        "deco_rect",
        "lumen_state",
        "fullscreen_mode",
        "floating",
    ] {
        require(
            before[field] == after[field],
            format!("Fixed unavailable placement changed {field}"),
        )?;
    }
    require(
        before["id"] == fixture.cid
            && before["pid"] == fixture.children.0[client].id()
            && before["lumen_state"].is_object(),
        "Refusal did not preserve the exact owned native client",
    )?;
    fs::write(
        fixture.options.output.join("constraint-fixed-command.json"),
        serde_json::to_vec_pretty(&json!({"refusal":refusal,"before":before,"after":after}))?,
    )?;
    Ok(())
}

pub(super) fn unchanged(fixture: &mut Fixture<'_>, kind: &str, original: &Value) -> Result<()> {
    thread::sleep(Duration::from_millis(200));
    require(
        fixture.outer_rect()? == *original && fixture.required()?["lumen_state"]["filled"] == false,
        format!("{kind} client accepted invalid left tile"),
    )?;
    Ok(())
}

pub(super) fn invalid_drag(fixture: &mut Fixture<'_>, kind: &str) -> Result<Value> {
    let original = fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(0.0, 360.0)?;
    fixture.collect(350)?;
    require(
        !fixture.phase(begin, "preview"),
        format!("{kind} client previewed invalid tile"),
    )?;
    call(
        &fixture.options.keyboard,
        &["-k", "Escape"],
        &fixture.values,
    )?;
    fixture.release()?;
    require(
        fixture.outer_rect()? == original,
        format!("{kind} client moved after Escape"),
    )?;
    Ok(original)
}

pub(super) fn close(fixture: &mut Fixture<'_>, client: usize) -> Result<()> {
    fixture.children.send(client, "q")?;
    fixture.children.wait_exit(client)?;
    wait("constraint client closure", || {
        Ok(fixture.window()?.is_none().then_some(()))
    })?;
    Ok(())
}

pub(super) fn limited(
    fixture: &mut Fixture<'_>,
    kind: &str,
    client: usize,
    original: &Value,
) -> Result<()> {
    if kind == "fixed" {
        constraints::fixed(fixture, original)?;
    }
    let command = format!("[con_id={}] lumen_window left", fixture.cid);
    if kind == "fixed" {
        constraints::refusal(fixture, client, &command)?;
    } else {
        fixture.ipc(&command)?;
    }
    constraints::unchanged(fixture, kind, original)?;
    let original = constraints::invalid_drag(fixture, kind)?;
    if kind == "bounded" {
        bounded::tile(fixture, &original)?;
        let (before, saved, response, after) = bounded::command(fixture)?;
        bounded::verify(fixture, &before, &saved, &response, &after)?;
        bounded::restore(fixture, &before, &saved, &response, &after)?;
    }
    Ok(())
}
