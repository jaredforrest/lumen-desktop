use super::*;
pub(super) fn bootstrap_check() -> Result<()> {
    let root = env::temp_dir().join(format!(
        "lumen-icon-bootstrap-{}-{}",
        std::process::id(),
        number()?
    ));
    fs::create_dir(&root)?;
    let result = (|| -> Result<()> {
        let (data, host) = launch(&root)?;
        let values = &data["environment"];
        let runtime = PathBuf::from(values["XDG_RUNTIME_DIR"].as_str().ok_or("runtime")?);
        require(
            data["args"]
                .as_array()
                .ok_or("args")?
                .iter()
                .any(|v| v == "--inside"),
            "missing child marker",
        )?;
        require(
            values["HOME"] != host.to_string_lossy().as_ref(),
            "host home leaked",
        )?;
        isolation(&values, &runtime)?;
        let config = data["configuration"].as_str().ok_or("configuration")?;
        require(
            config.contains("<auth>EXTERNAL</auth>")
                && !["<include", "<servicedir", "<standard_session_servicedirs"]
                    .iter()
                    .any(|v| config.contains(v)),
            "activation paths present",
        )?;
        require(!runtime.exists(), "private runtime survived")?;
        println!("PASS icon render bootstrap");
        Ok(())
    })();
    let _ = fs::remove_dir_all(root);
    result
}
fn launch(root: &Path) -> Result<(Value, PathBuf)> {
    let bin = root.join("bin");
    fs::create_dir(&bin)?;
    symlink(env::current_exe()?, bin.join("dbus-run-session"))?;
    let output = root.join("output");
    let capture = root.join("capture.json");
    let host = root.join("host-home");
    let mut child = Command::new(env::current_exe()?);
    child
        .arg("--assets")
        .arg(&root)
        .arg("--output")
        .arg(&output)
        .arg("--launcher")
        .arg(env::current_exe()?);
    child
        .env("PATH", format!("{}:{}", bin.display(), env::var("PATH")?))
        .env("ICON_BOOTSTRAP_CAPTURE", &capture)
        .env("HOME", &host);
    child
        .env("DISPLAY", ":host")
        .env("WAYLAND_DISPLAY", "host-wayland")
        .env("SWAYSOCK", "host-sway")
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/host-session")
        .env("AT_SPI_BUS_ADDRESS", "unix:path=/host-accessibility");
    let outcome = child.output()?;
    require(
        outcome.status.success(),
        format!("outer entry: {}", String::from_utf8_lossy(&outcome.stderr)),
    )?;
    let data: Value = serde_json::from_slice(&fs::read(capture)?)?;
    Ok((data, host))
}
fn isolation(values: &Value, runtime: &Path) -> Result<()> {
    for key in [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
    ] {
        require(
            Path::new(values[key].as_str().ok_or("private path")?).starts_with(&runtime),
            format!("{key} escaped runtime"),
        )?;
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        require(values[key].is_null(), format!("{key} leaked"))?;
    }
    require(
        values["DBUS_SYSTEM_BUS_ADDRESS"]
            == format!("unix:path={}/no-system-bus", runtime.display()),
        "system bus not inert",
    )?;
    Ok(())
}
