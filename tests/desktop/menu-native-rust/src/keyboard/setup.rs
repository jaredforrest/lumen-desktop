use super::*;
pub(super) fn built_in(f: &mut Fixture) -> Result<Value> {
    f.client("menu-source")?;
    f.open_menu("Desktop", "menu-source")?;
    let builtin_text = state(&f)?["text"].clone();
    require(
        builtin_text["scale"] == 1.5
            && builtin_text["rows"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["size"] == 20 && row["width"].as_f64().is_some_and(|width| width > 0.)
                })
            }),
        "Enlarged production built-in menu text missing",
    )?;
    save(&f.options.output.join("builtin-text.json"), &builtin_text)?;
    traverse(f)?;
    Ok(builtin_text)
}
fn display(f: &mut Fixture) -> Result<()> {
    let display_file = f.options.output.join("xdisplay");
    let executable = std::env::current_exe()?;
    let executable = executable.to_str().ok_or("Executable path UTF-8")?;
    let display_file_str = display_file.to_str().ok_or("Display path UTF-8")?;
    require(
        !executable.contains('\'') && !display_file_str.contains('\''),
        "Probe path contains quote",
    )?;
    f.call(
        "swaymsg",
        &[
            "exec",
            &format!("'{executable}' display-probe '{display_file_str}'"),
        ],
    )?;
    let display = wait("private XWayland display", || {
        Ok(fs::read_to_string(&display_file)
            .ok()
            .filter(|text| !text.is_empty()))
    })?;
    f.vars.insert("DISPLAY".into(), display);
    f.vars.insert("GDK_BACKEND".into(), "x11".into());
    Ok(())
}
pub(super) fn start(f: &mut Fixture) -> Result<(usize, Value)> {
    display(f)?;
    let exporter_bin = f
        .options
        .exporter
        .clone()
        .ok_or("--exporter required for keyboard scenario")?;
    let output = f.options.output.display().to_string();
    let exporter = f.launch(&exporter_bin, &["--output", &output], "exporter.log", false)?;
    wait_true("same-process private exporter", || {
        crate::harness::name_owned(&f.session, EXPORTER_NAME)
    })?;
    let identity = same_identity(&f, f.processes[exporter].pid())?;
    f.call("swaymsg", &["[title=\"Menu Exporter Fixture\"]", "focus"])?;
    wait_true("installed registrar and exporter layout", || {
        let state = state(&f)?;
        Ok(state["bridge"]["supported"] == true && state["bridge"]["revision"] == 1)
    })?;
    Ok((exporter, identity))
}
fn traverse(f: &Fixture) -> Result<()> {
    f.key(&["-k", "Down", "-k", "Right"])?;
    wait_true("Right moves from Desktop to Application", || {
        Ok(state(&f)?["menu"] == "Application")
    })?;
    f.key(&["-k", "Right"])?;
    wait_true("Right moves to native Window", || {
        Ok(state(&f)?["menu"] == "Window")
    })?;
    f.key(&["-k", "Left"])?;
    wait_true("Left returns to Application", || {
        Ok(state(&f)?["menu"] == "Application")
    })?;
    f.key(&["-k", "Left"])?;
    wait_true("Left returns to Desktop", || {
        Ok(state(&f)?["menu"] == "Desktop")
    })?;
    f.key(&["-k", "Escape"])?;
    wait_true("Escape dismisses heading session", || {
        Ok(state(&f)?["menu"] == "")
    })?;
    Ok(())
}
