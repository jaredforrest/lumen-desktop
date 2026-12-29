use super::*;

pub(super) fn jobs(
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
    wait("Files operations socket", || {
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
    fixture: &SelectionFixture,
    children: &mut Children,
) -> Result<(PathBuf, PathBuf)> {
    let config = fixture.0.out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfor_window [all] floating enable, border pixel 0\n",
    )?;
    children.launch(
        options.sway.to_str().ok_or("Sway path invalid")?,
        &[
            "--unsupported-gpu",
            "-c",
            config.to_str().ok_or("Sway config invalid")?,
        ],
        &fixture.0.envs,
        &fixture.0.out.join("sway.log"),
        false,
    )?;
    let socket = wait("Sway socket", || first_match(runtime, "sway-ipc"))?;
    let display = wait("Wayland display", || first_wayland(runtime))?;
    Ok((socket, display))
}

pub(super) fn shell(
    fixture: &mut SelectionFixture,
    children: &mut Children,
    socket: &std::path::Path,
    display: &std::path::Path,
) -> Result<Value> {
    fixture
        .0
        .envs
        .insert("SWAYSOCK".into(), socket.display().to_string());
    fixture.0.envs.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Display missing")?
            .to_string_lossy()
            .into_owned(),
    );
    children.launch(
        "quickshell",
        &["-p", fixture.0.qml.to_str().ok_or("QML path invalid")?],
        &fixture.0.envs,
        &fixture.0.out.join("shell.log"),
        false,
    )?;
    fixture.wait("Files rows", |v| v["ready"] == true)?;
    let files_window = fixture.0.window()?;
    fixture.focus_window(&files_window)?;
    Ok(files_window)
}

pub(super) fn input(
    options: &Options,
    fixture: &Fixture,
    children: &mut Children,
) -> Result<usize> {
    // Keep a keyboard attached for the full sandbox lifetime. Losing the last
    // keyboard drops Wayland focus between separate shortcut invocations.
    children.launch(
        "wtype",
        &["-s", "300000"],
        &fixture.envs,
        &fixture.out.join("keyboard.log"),
        false,
    )?;
    let pointer = children.launch(
        options.pointer.to_str().ok_or("Pointer binary invalid")?,
        &["pointer", "move", "0", "0"],
        &fixture.envs,
        &fixture.out.join("pointer.log"),
        true,
    )?;
    // The interactive driver creates its pointer on the first motion.
    fixture.pointer(children, pointer, "m 0 0")?;
    wait("virtual pointer on the private seat", || {
        let seats = call("swaymsg", &["-r", "-t", "get_seats"], &fixture.envs)?;
        Ok(seats.contains("0:0:wlr_virtual_pointer_v1").then_some(()))
    })?;
    Ok(pointer)
}
