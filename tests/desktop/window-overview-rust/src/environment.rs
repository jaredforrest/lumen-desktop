use super::*;
pub(super) fn environment(launcher: &Path, private: &PrivateRoot) -> Result<Environment> {
    let mut values = launcher_environment(launcher)?;
    for key in [
        "HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
    ] {
        let path = private.0.join(key.to_lowercase());
        fs::create_dir(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        values.insert(key.to_owned(), path.display().to_string());
    }
    for key in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "1"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        // This headless compositor has no input-method service. Use Qt’s local Compose handler.
        ("QT_IM_MODULE", "compose"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        values.insert(key.to_owned(), value.to_owned());
    }
    Ok(values)
}
pub(super) fn bus(private: &PrivateRoot, values: &mut Environment, output: &Path) -> Result<Child> {
    let bus_config = private.0.join("bus.conf");
    fs::write(
        &bus_config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            values["XDG_RUNTIME_DIR"]
        ),
    )?;
    let bus_log = File::create(output.join("bus.log"))?;
    let mut bus = Command::new(program("dbus-daemon", &*values)?)
        .arg("--nofork")
        .arg("--print-address=1")
        .arg(format!("--config-file={}", bus_config.display()))
        .env_clear()
        .envs(&*values)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(bus_log))
        .process_group(0)
        .spawn()?;
    let stdout = bus.stdout.take().ok_or("Bus address pipe missing")?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut address = String::new();
        let result = BufReader::new(stdout)
            .read_line(&mut address)
            .map(|_| address);
        let _ = sender.send(result);
    });
    let address = receiver.recv_timeout(Duration::from_secs(5))??;
    require(
        address.starts_with("unix:"),
        format!(
            "Private bus did not start: {}",
            fs::read_to_string(output.join("bus.log")).unwrap_or_default()
        ),
    )?;
    values.insert("DBUS_SESSION_BUS_ADDRESS".into(), address.trim().into());
    Ok(bus)
}
