use super::*;

pub(super) fn require_foreground(f: &mut Fixture, id: u64) -> Result<()> {
    require(
        focused(f)? == id && view(f, id)?["lumen_all_desktops"]["enabled"] == true,
        "Foreground clear requires focused assigned native identity",
    )?;
    Ok(())
}

pub(super) fn foreground(f: &mut Fixture, id: u64) -> Result<Value> {
    let before = f.tree()?;
    let clear = request(f, &operation(&view(f, id)?, false)?, None)?;
    wait_true(
        "foreground clear keeps exact native view usable at origin",
        || {
            let node = view(f, id)?;
            save(
                &f.options.output.join("foreground-clear.json"),
                &json!({"before":before,"after":f.tree()?,"workspace":current_workspace(f)?}),
            )?;
            Ok(node["lumen_all_desktops"]["enabled"] == false
                && node["visible"] == true
                && focused(f)? == id
                && current_workspace(f)?["name"] == "1")
        },
    )?;
    Ok(clear)
}

pub(super) fn prepare_click(
    f: &mut Fixture,
    id: u64,
    folder: &std::path::Path,
) -> Result<(usize, std::path::PathBuf, usize, Value)> {
    require(
        view(f, id)?["name"] == "Lifecycle document 1",
        "Instrumented exact clear recipient",
    )?;
    let count = clicks(folder)?;
    let driver = lock::pinned(f, "wlrctl")?;
    let log = f.options.output.join("clear-pointer.log");
    let pointer =
        f.launch_input_args(&driver, &["pointer", "move", "0", "0"], "clear-pointer.log")?;
    lock::pointer(f, pointer, &log, 1, "m 0 0\n")?;
    request(f, "seat seat0 cursor set 0 0", None)?;
    let node = view(f, id)?;
    Ok((count, log, pointer, node))
}

pub(super) fn verify_press(
    f: &mut Fixture,
    id: u64,
    folder: &std::path::Path,
    PointerDriver { log, pointer }: PointerDriver<'_>,
    (node, count): (&Value, usize),
) -> Result<()> {
    let x = node["rect"]["x"].as_i64().ok_or("Clear x")?
        + node["window_rect"]["width"].as_i64().ok_or("Clear width")? / 2;
    let y = node["rect"]["y"].as_i64().ok_or("Clear y")?
        + node["window_rect"]["height"]
            .as_i64()
            .ok_or("Clear height")?
            / 2;
    let previous = pointer_witness(folder)?["sequence"].as_u64().unwrap_or(0);
    lock::pointer(f, pointer, log, 2, &format!("m {x} {y}\n"))?;
    wait_pointer_witness(f, folder, previous, (x, y), (id, "foreground-clear"))?;
    lock::pointer(f, pointer, log, 3, "p\nr\n")?;
    wait_true(
        "foreground cleared view receives actual GTK pointer input",
        || Ok(clicks(folder)? == count + 1 && focused(f)? == id),
    )?;
    require_press_at(folder, x, y, &view(f, id)?)?;
    Ok(())
}

pub(super) fn launch_source(f: &mut Fixture, id: u64) -> Result<u64> {
    request(f, &operation(&view(f, id)?, true)?, None)?;
    let source_folder = f.options.output.join("clear-source");
    fs::create_dir(&source_folder)?;
    request(f, "workspace 2", None)?;
    let program = f.sibling("lifecycle-client")?;
    let process = f.launch(
        &program,
        &[
            source_folder.to_str().ok_or("Clear source path")?,
            "org.example.ClearSource",
        ],
        "clear-source.log",
    )?;
    let pid = f.processes[process].0.id();
    let source = wait("independent clear source", || {
        Ok(nodes(f)?
            .iter()
            .find(|n| n["pid"] == pid)
            .and_then(|n| n["id"].as_u64()))
    })?;
    request(f, &format!("[con_id={source}] focus"), None)?;
    Ok(source)
}

pub(super) fn background(f: &mut Fixture, id: u64, source: u64) -> Result<Value> {
    let before = f.tree()?;
    let source_before = view(f, source)?;
    request(f, &operation(&view(f, id)?, false)?, None)?;
    let after = f.tree()?;
    save(
        &f.options.output.join("background-clear.json"),
        &json!({"before":before,"after":after,"sourceBefore":source_before,"sourceAfter":view(f,source)?,
                "workspace":current_workspace(f)?}),
    )?;
    Ok(source_before)
}

pub(super) fn verify_background(
    f: &mut Fixture,
    id: u64,
    source: u64,
    source_before: &Value,
) -> Result<()> {
    require(
        view(f, id)?["lumen_all_desktops"]["enabled"] == false
            && view(f, id)?["visible"] == false
            && focused(f)? == source
            && current_workspace(f)?["name"] == "2"
            && structural(&view(f, source)?) == structural(source_before)
            && view(f, source)?["foreign_toplevel_identifier"]
                == source_before["foreign_toplevel_identifier"],
        "Background clear changed independent source focus, layout or desktop",
    )?;
    Ok(())
}
