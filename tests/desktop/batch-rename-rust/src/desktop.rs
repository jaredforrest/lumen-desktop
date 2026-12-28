use super::*;

pub(super) fn file_jobs(
    runtime: &std::path::Path,
    fixture: &Fixture,
    children: &mut Children,
) -> Result<()> {
    let file_jobs = fixture
        .envs
        .get("LUMEN_FILE_JOBS_BIN")
        .ok_or("File jobs binary missing")?;
    children.launch(
        file_jobs,
        &["serve"],
        &fixture.envs,
        &fixture.out.join("file-jobs.log"),
        false,
    )?;
    wait("file operations socket", || {
        Ok(runtime
            .join("lumen-file-operations.sock")
            .exists()
            .then_some(()))
    })?;
    Ok(())
}

pub(super) fn compositor(
    options: &Options,
    runtime: &std::path::Path,
    fixture: Fixture,
    children: &mut Children,
) -> Result<Fixture> {
    let config = fixture.out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfor_window [all] floating enable, border pixel 0\n",
    )?;
    children.launch(
        options.sway.to_str().ok_or("Sway path invalid")?,
        &[
            "--unsupported-gpu",
            "-c",
            config.to_str().ok_or("Config path invalid")?,
        ],
        &fixture.envs,
        &fixture.out.join("sway.log"),
        false,
    )?;
    let socket = wait("Sway socket", || first_match(runtime, "sway-ipc"))?;
    let wayland = wait("Wayland display", || first_wayland(runtime))?;
    let mut fixture = fixture;
    fixture
        .envs
        .insert("SWAYSOCK".into(), socket.display().to_string());
    fixture.envs.insert(
        "WAYLAND_DISPLAY".into(),
        wayland
            .file_name()
            .ok_or("Wayland name missing")?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(fixture)
}

pub(super) fn window(fixture: &Fixture, children: &mut Children) -> Result<()> {
    children.launch(
        "quickshell",
        &["-p", fixture.qml.to_str().ok_or("QML path invalid")?],
        &fixture.envs,
        &fixture.out.join("shell.log"),
        false,
    )?;
    wait("Files ready", || {
        Ok((fixture.state()?["ready"] == true).then_some(()))
    })?;
    let native = wait("Files window", || fixture.window())?;
    call(
        "swaymsg",
        &[&format!(
            "[con_id={}] focus",
            native["id"].as_u64().ok_or("Native ID missing")?
        )],
        &fixture.envs,
    )?;
    Ok(())
}

pub(super) fn input(
    options: &Options,
    fixture: &Fixture,
    children: &mut Children,
) -> Result<usize> {
    children.launch(
        "wtype",
        &["-s", "60000"],
        &fixture.envs,
        &fixture.out.join("keyboard.log"),
        false,
    )?;
    let pointer = children.launch(
        options.pointer.to_str().ok_or("Pointer path invalid")?,
        &["pointer", "move", "0", "0"],
        &fixture.envs,
        &fixture.out.join("pointer.log"),
        true,
    )?;
    Ok(pointer)
}
