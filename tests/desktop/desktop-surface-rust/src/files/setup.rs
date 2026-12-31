use super::*;

pub(super) fn launch(f: &mut Fixture) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let folder = f.desktop.join("Folder");
    fs::create_dir(&folder)?;
    let one = f.desktop.join("one.txt");
    fs::write(&one, "Disposable desktop fixture")?;
    let qml = f.options.output.join("fixture.qml");
    fs::write(
        &qml,
        include_str!("../../files.qml")
            .replace("@ASSETS@", &f.assets.display().to_string())
            .replace(
                "@LAYER@",
                if f.options.layer == "top" {
                    "Top"
                } else {
                    "Bottom"
                },
            ),
    )?;
    f.start(
        "output HEADLESS-1 resolution 1440x1000\nxwayland disable\nseat seat0 fallback true\n",
        "30000",
    )?;
    f.launch(
        "quickshell",
        &["-p", qml.to_str().ok_or("QML path")?],
        "shell",
        false,
    )?;
    wait_true("Desktop Files rows", || Ok(state(f, &qml)?["count"] == 2))?;
    require(
        state(f, &qml)?["path"] == f.desktop.display().to_string()
            && state(f, &qml)?["error"] == "",
        "Wrong Desktop directory or error",
    )?;
    Ok((folder, one, qml))
}

pub(super) fn click(f: &mut Fixture, one: &std::path::Path, qml: &std::path::Path) -> Result<()> {
    f.screenshot("desktop.png", false)?;
    f.cursor(1360, 180)?;
    gesture(f, &[("m 10 10", 150), ("p", 150), ("r", 300)])?;
    f.screenshot("clicked.png", true)?;
    let click = json!({"state":state(f,qml)?,"seats":serde_json::from_str::<Value>(&f.sway(&["-t","get_seats","-r"])?)?,
            "inputs":serde_json::from_str::<Value>(&f.sway(&["-t","get_inputs","-r"])?)?,"pointer_exit":null});
    save(&f.options.output.join("click-state.json"), &click)?;
    wait_true("Desktop selection", || {
        Ok(state(f, qml)?["selected"] == json!([one.display().to_string()]))
    })?;
    Ok(())
}

pub(super) fn trash_escape(
    f: &mut Fixture,
    one: &std::path::Path,
    qml: &std::path::Path,
) -> Result<PathBuf> {
    f.key("Delete")?;
    wait_true("Trash confirmation", || {
        Ok(state(f, qml)?["confirm"] == true)
    })?;
    require(one.exists(), "Trash ran before confirmation")?;
    f.screenshot("confirmation.png", false)?;
    f.key("Escape")?;
    wait_true("Trash Escape", || Ok(state(f, qml)?["confirm"] == false))?;
    require(one.exists(), "Escape trashed file")?;
    ipc(f, qml, "rename", &["renamed.txt"])?;
    let renamed = f.desktop.join("renamed.txt");
    wait_true("Desktop rename", || Ok(renamed.exists() && !one.exists()))?;
    Ok(renamed)
}
