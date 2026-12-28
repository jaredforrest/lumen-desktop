use super::*;
pub(super) fn inside(options: Options) -> Result<()> {
    if options.acceptance {
        return acceptance::run(options);
    }
    let source = fs::canonicalize(&options.source)?;
    if !source.join("ForceQuitDialog.qml").is_file() {
        return Err(fail("Production Force Quit source required"));
    }
    fs::create_dir(&options.output)?;
    let root = fs::canonicalize(&options.output)?;
    let runtime = tempfile::tempdir()?;
    let mut envs = environment(&root, &runtime)?;
    let (fixture, sway_config) = prepare(&root, &source)?;
    let mut children = Vec::<Child>::new();
    let result = (|| {
        children.push(spawn(
            &options.sway,
            &[
                "--unsupported-gpu",
                "-c",
                sway_config.to_str().ok_or("Invalid Sway config")?,
            ],
            &envs,
            &root.join("sway.log"),
        )?);
        sockets(&runtime, &mut envs)?;
        start_shell(&mut children, &options, &fixture, &envs, &root)?;
        cancellation(&fixture, &root, &options, &envs)?;
        verify(&root)?;
        Ok(())
    })();
    stop(&mut children);
    result
}
fn sockets(runtime: &tempfile::TempDir, envs: &mut Environment) -> Result<()> {
    let socket = wait("Sway socket", || {
        first_match(runtime.path(), "sway-ipc.", ".sock")
    })?;
    envs.insert("SWAYSOCK".into(), socket.display().to_string());
    let display = wait("Wayland display", || {
        Ok(fs::read_dir(runtime.path())?
            .filter_map(|row| row.ok().map(|item| item.path()))
            .find(|path| {
                path.file_name().is_some_and(|name| {
                    let name = name.to_string_lossy();
                    name.starts_with("wayland-") && !name.ends_with(".lock")
                })
            }))
    })?;
    envs.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Missing display name")?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(())
}
fn cancellation(fixture: &Path, root: &Path, options: &Options, envs: &Environment) -> Result<()> {
    for theme in ["light", "dark"] {
        call(
            Path::new("quickshell"),
            &[
                "-p",
                fixture.to_str().ok_or("Invalid fixture path")?,
                "ipc",
                "call",
                "fixture",
                "openDialog",
                if theme == "dark" { "true" } else { "false" },
            ],
            &envs,
        )?;
        wait("confirmation readiness", || {
            Ok(status(&fixture, &envs)
                .ok()
                .and_then(|value| (value["phase"] == "ready").then_some(())))
        })?;
        thread::sleep(Duration::from_millis(150));
        call(
            Path::new("grim"),
            &[root
                .join(format!("{theme}.png"))
                .to_str()
                .ok_or("Invalid screenshot path")?],
            &envs,
        )?;
        call(&options.wtype, &["-k", "Escape"], &envs)?;
        wait("Escape cancellation", || {
            Ok(status(&fixture, &envs)
                .ok()
                .and_then(|value| (value["visible"] == false).then_some(())))
        })?;
    }
    Ok(())
}
fn verify(root: &Path) -> Result<()> {
    let log = root.join("requests.jsonl");
    let calls = wait("two cancel requests", || {
        let Ok(text) = fs::read_to_string(&log) else {
            return Ok(None);
        };
        let rows = text
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<serde_json::Result<Vec<_>>>()?;
        Ok((rows.iter().filter(|row| row["action"] == "cancel").count() == 2).then_some(rows))
    })?;
    if calls.iter().any(|row| row["action"] == "confirm") {
        return Err(fail("Force Quit fixture sent a termination request"));
    }
    fs::write(
        root.join("result.json"),
        serde_json::to_string_pretty(
            &json!({"passed":true,"themes":["light","dark"],"escapeCancelled":2,"terminationRequests":0}),
        )?,
    )?;
    println!("PASS private Force Quit light/dark surfaces and Escape cancellation");
    Ok(())
}
fn start_shell(
    children: &mut Vec<Child>,
    options: &Options,
    fixture: &Path,
    envs: &Environment,
    root: &Path,
) -> Result<()> {
    children.push(spawn(
        &options.wtype,
        &["-s", "30000"],
        &envs,
        &root.join("keyboard.log"),
    )?);
    thread::sleep(Duration::from_millis(200));
    children.push(spawn(
        Path::new("quickshell"),
        &["-p", fixture.to_str().ok_or("Invalid fixture path")?],
        &envs,
        &root.join("shell.log"),
    )?);
    wait("QML readiness", || {
        Ok(status(&fixture, &envs)
            .ok()
            .and_then(|value| (value["phase"] == "closed").then_some(())))
    })?;
    Ok(())
}
fn prepare(root: &Path, source: &Path) -> Result<(PathBuf, PathBuf)> {
    let fixture_dir = root.join("fixture");
    fs::create_dir(&fixture_dir)?;
    let fixture = fixture_dir.join("shell.qml");
    fs::write(
        &fixture,
        include_str!("../fixture.qml")
            .replace("@SHELL_URI@", &format!("file://{}", source.display())),
    )?;
    let sway_config = root.join("sway.conf");
    fs::write(
        &sway_config,
        "output HEADLESS-1 resolution 900x650\nseat seat0 fallback true\n",
    )?;
    Ok((fixture, sway_config))
}
