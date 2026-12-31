use super::*;

pub(super) fn bus(
    output: &std::path::Path,
    values: &mut BTreeMap<String, String>,
) -> Result<Managed> {
    let bus_config = output.join("bus.conf");
    fs::write(
        &bus_config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            values["XDG_RUNTIME_DIR"]
        ),
    )?;
    let (bus, address) = start_bus(
        &program("dbus-daemon", values)?,
        &bus_config,
        output,
        values,
    )?;
    values.insert("DBUS_SESSION_BUS_ADDRESS".into(), address);
    Ok(bus)
}

pub(super) fn configure(
    options: &Options,
    output: &std::path::Path,
    values: &mut BTreeMap<String, String>,
) -> Result<PathBuf> {
    let sway_config = output.join("sway.conf");
    fs::write(
        &sway_config,
        if options.corner_preview {
            "output * resolution 2560x1440\ncorner_radius 12\nsmart_corner_radius disable\ndefault_floating_border \
                normal 2\nclient.focused #c8c8c8 #f2f2f2 #111111 #c8c8c8 #c8c8c8\n"
        } else {
            "output * resolution 800x600\n"
        },
    )?;
    values.insert("WLR_BACKENDS".into(), "headless".into());
    values.insert("WLR_RENDERER".into(), "pixman".into());
    environment::renderer(options, values)?;
    values.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/absent-system-bus", values["XDG_RUNTIME_DIR"]),
    );
    values.insert("WLR_LIBINPUT_NO_DEVICES".into(), "1".into());
    Ok(sway_config)
}

pub(super) fn compositor(
    sway_binary: &std::path::Path,
    output: &std::path::Path,
    values: &mut BTreeMap<String, String>,
    sway_config: &std::path::Path,
) -> Result<Managed> {
    let compositor_log = output.join("compositor.log");
    let log = File::create(&compositor_log)?;
    let mut sway = Managed(
        Command::new(sway_binary)
            .args(["--unsupported-gpu", "-d", "-c"])
            .arg(sway_config)
            .env_clear()
            .envs(&*values)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .spawn()?,
    );
    let display = wait_display(
        Path::new(&values["XDG_RUNTIME_DIR"]),
        &mut sway,
        &compositor_log,
    )?;
    values.insert("WAYLAND_DISPLAY".into(), display);
    Ok(sway)
}

pub(super) fn connect(values: &mut BTreeMap<String, String>) -> Result<()> {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(socket) = fs::read_dir(&values["XDG_RUNTIME_DIR"])?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .find(|path| {
                path.file_name().is_some_and(|name| {
                    name.to_string_lossy().starts_with("sway-ipc.")
                        && name.to_string_lossy().ends_with(".sock")
                })
            })
        {
            values.insert("SWAYSOCK".into(), socket.display().to_string());
            break;
        }
        require(Instant::now() < until, "Private compositor IPC unavailable")?;
        thread::sleep(Duration::from_millis(25));
    }
    values.insert("QT_QPA_PLATFORM".into(), "wayland".into());
    Ok(())
}
