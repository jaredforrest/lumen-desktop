use super::*;
pub(super) fn launch_app(f: &mut Fixture, service: &std::path::Path) -> Result<Value> {
    f.launch(
        "foot",
        &[
            "--app-id=fixture-a",
            "--title=Fixture Original App",
            "sleep",
            "120",
        ],
        "original-app",
        false,
    )?;
    wait_true("Original native app", || {
        Ok(app_window(&f.tree()?, "fixture-a").is_some())
    })?;
    let original_window =
        app_window(&f.tree()?, "fixture-a").ok_or("Missing app window")?["id"].clone();
    f.call(
        service.to_str().ok_or("Service path")?,
        &[
            "--set",
            "dockPins",
            r#"["fixture-a","fixture-b","unknown-retained"]"#,
        ],
    )?;
    reset(f)?;
    f.ipc("running", &[])?;
    wait_true("Running pinned app", || {
        Ok(keys(&f.state()?).contains(&"a".to_owned()))
    })?;
    Ok(original_window)
}
pub(super) fn unpin(
    f: &mut Fixture,
    position: &mut Position,
    original_window: Value,
) -> Result<()> {
    let count = writes(f)?;
    press(f, position, "a")?;
    outside(f, position)?;
    button(f, "r")?;
    wait_true("Running pin removal", || {
        Ok(writes(f)? == count + 1 && f.state()?["busy"] == false)
    })?;
    require(
        keys(&f.state()?).contains(&"fixture-a".to_owned())
            && f.state()?["pins"]
                .as_array()
                .is_some_and(|pins| !pins.iter().any(|pin| pin == "fixture-a")),
        "Running app disappeared or stayed pinned",
    )?;
    require(
        app_window(&f.tree()?, "fixture-a").is_some_and(|node| node["id"] == original_window),
        "Running native window changed",
    )?;
    Ok(())
}
pub(super) fn running(f: &mut Fixture, position: &mut Position) -> Result<()> {
    let count = writes(f)?;
    press(f, position, "fixture-a")?;
    outside(f, position)?;
    button(f, "r")?;
    require(
        writes(f)? == count && keys(&f.state()?).contains(&"fixture-a".to_owned()),
        "Unpinned running app removed",
    )?;
    Ok(())
}
pub(super) fn aliases(f: &mut Fixture, position: &mut Position) -> Result<()> {
    for key in [
        format!(
            "file:{}",
            f.options.output.join("Original report.txt").display()
        ),
        format!(
            "folder:{}",
            f.options.output.join("Original folder").display()
        ),
    ] {
        let count = writes(f)?;
        press(f, position, &key)?;
        outside(f, position)?;
        button(f, "r")?;
        wait_true("Dock alias removal", || {
            Ok(writes(f)? == count + 1 && f.state()?["busy"] == false)
        })?;
        require(!keys(&f.state()?).contains(&key), "Dock alias remains")?;
    }
    Ok(())
}
pub(super) fn originals(f: &mut Fixture) -> Result<()> {
    require(
        f.options.output.join("Fixture A.desktop").is_file()
            && fs::read_to_string(f.options.output.join("Original report.txt"))?
                == "original file remains"
            && f.options.output.join("Original folder").is_dir()
            && f.state()?["activations"] == json!([]),
        "Alias removal changed resources",
    )?;
    Ok(())
}
