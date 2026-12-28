use super::*;

pub(super) fn private_env(private: &tempfile::TempDir) -> Result<BTreeMap<String, String>> {
    let values = environment(private.path());
    require(
        values
            .get("DBUS_SESSION_BUS_ADDRESS")
            .is_some_and(|address| address.starts_with("unix:")),
        "Private session bus required",
    )?;
    Ok(values)
}

pub(super) fn assets(
    options: &Options,
    private: &tempfile::TempDir,
    output: &Path,
) -> Result<(PathBuf, PathBuf)> {
    for key in ["config", "cache", "state", "data"] {
        fs::create_dir(private.path().join(key))?;
    }
    let fixture = output.join("dock-matrix.qml");
    let assets = fs::canonicalize(&options.assets)?;
    let url = format!("file://{}", assets.display());
    let qml = include_str!("../fixture.qml");
    require(
        qml.matches("@SHELL_ASSETS@").count() == 1,
        "QML asset import seam changed",
    )?;
    fs::write(&fixture, qml.replace("@SHELL_ASSETS@", &url))?;
    let sway_config = output.join("sway.conf");
    fs::write(
        &sway_config,
        "output HEADLESS-1 resolution 1000x700\nseat seat0 fallback true\n",
    )?;
    Ok((fixture, sway_config))
}

pub(super) fn compositor(
    options: &Options,
    private: &tempfile::TempDir,
    values: &mut BTreeMap<String, String>,
    output: &Path,
    sway_config: &std::path::Path,
    children: &mut Children,
) -> Result<()> {
    children.launch(
        &options.sway,
        &[
            "--unsupported-gpu",
            "-c",
            sway_config.to_str().ok_or("Sway config path invalid")?,
        ],
        values,
        &output.join("sway.log"),
        false,
    )?;
    let socket = wait("Sway IPC", || {
        first_file(private.path(), "sway-ipc.", ".lock")
    })?;
    values.insert("SWAYSOCK".into(), socket.display().to_string());
    let display = wait("Wayland display", || {
        first_file(private.path(), "wayland-", ".lock")
    })?;
    values.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Display filename invalid")?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(())
}

pub(super) fn launch(
    options: &Options,
    values: &BTreeMap<String, String>,
    output: &Path,
    fixture: &std::path::Path,
    qs: &std::path::Path,
    children: &mut Children,
) -> Result<usize> {
    let pointer_index = children.launch(
        &options.pointer,
        &["pointer", "move", "0", "0"],
        values,
        &output.join("pointer.log"),
        true,
    )?;
    thread::sleep(Duration::from_millis(200));
    children.launch(
        qs,
        &["-p", fixture.to_str().ok_or("Fixture path invalid")?],
        values,
        &output.join("shell.log"),
        false,
    )?;
    wait("Dock initial width", || {
        let state = status(qs, fixture, values)?;
        Ok((number(&state, "width")? > 0.0).then_some(()))
    })?;
    Ok(pointer_index)
}
