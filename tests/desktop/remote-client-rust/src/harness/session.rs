use super::*;
fn environment(o: &Options) -> BTreeMap<String, String> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
        "GTK_MODULES",
        "NO_AT_BRIDGE",
    ] {
        values.remove(key);
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
        ("WLR_RENDERER", if o.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if o.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", if o.effects { "0" } else { "1" }),
        ("MESA_LOADER_DRIVER_OVERRIDE", "llvmpipe"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("GTK_A11Y", "atspi"),
        ("GDK_BACKEND", "wayland"),
        ("LUMEN_TEST_SEAT", "seat0"),
        ("GIO_USE_VFS", "local"),
        ("GIO_USE_VOLUME_MONITOR", "unix"),
        ("G_MESSAGES_DEBUG", "remmina"),
        ("XDG_CURRENT_DESKTOP", "Lumen"),
        ("DESKTOP_SESSION", "lumen"),
    ] {
        values.insert(key.into(), value.into());
    }
    values.insert("FONTCONFIG_FILE".into(), s(&o.tool("font-config")));
    values.insert(
        "LIBGL_DRIVERS_PATH".into(),
        s(&o.tool("software-driver").join("lib/dri")),
    );
    values.insert(
        "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
        s(&o.tool("software-driver")
            .join("share/glvnd/egl_vendor.d/50_mesa.json")),
    );
    values.insert(
        "XDG_DATA_DIRS".into(),
        format!(
            "{}:{}",
            o.tool("icons").join("share").display(),
            o.tool("remmina").join("share").display()
        ),
    );
    let address = "unix:path=/run/fixture/remote-bus";
    values.insert("DBUS_SESSION_BUS_ADDRESS".into(), address.into());
    values.insert("DBUS_SYSTEM_BUS_ADDRESS".into(), address.into());
    values
}
fn start_bus(o: &Options, values: &BTreeMap<String, String>) -> Result<(Connection, Child)> {
    let address = values["DBUS_SESSION_BUS_ADDRESS"].as_str();
    let bus_config = o.output.join("bus.conf");
    fs::write(
        &bus_config,
        format!(
            "<busconfig><type>session</type><listen>{address}</listen><auth>EXTERNAL</auth><policy \
                context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow \
                own=\"*\"/></policy></busconfig>"
        ),
    )?;
    let bus_log = File::create(o.output.join("bus.log"))?;
    let mut command = Command::new("dbus-daemon");
    command
        .args(["--nofork", "--config-file"])
        .arg(&bus_config)
        .env_clear()
        .envs(values)
        .stdout(Stdio::from(bus_log.try_clone()?))
        .stderr(Stdio::from(bus_log));
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let child = command.spawn()?;
    wait("private bus socket", || {
        Ok(Path::new("/run/fixture/remote-bus").exists().then_some(()))
    })?;
    let bus = zbus::blocking::connection::Builder::address(address)?.build()?;
    Ok((bus, child))
}
fn private_home(o: &Options) -> Result<PathBuf> {
    ensure(
        env::var("HOME")? == "/home/fixture" && !Path::new("/.old-root").exists(),
        "Full private namespace required",
    )?;
    fs::create_dir(&o.output)?;
    fs::set_permissions(&o.output, fs::Permissions::from_mode(0o700))?;
    let private = PathBuf::from("/home/fixture/private");
    fs::create_dir(&private)?;
    fs::set_permissions(&private, fs::Permissions::from_mode(0o700))?;
    Ok(private)
}
pub fn inside(o: Options) -> Result<()> {
    let private = private_home(&o)?;
    let mut random = [0_u8; 256];
    File::open("/dev/urandom")?.read_exact(&mut random)?;
    let mut guard = ArtifactSecrets::new();
    let password = guard.add(format!(
        "Disposable-{}",
        random[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    ))?;
    guard.add(base64::engine::general_purpose::STANDARD.encode(password.as_bytes()))?;
    let values = environment(&o);
    let (bus, child) = start_bus(&o, &values)?;
    let out = o.output.clone();
    let profile = PathBuf::from(values.get("XDG_DATA_HOME").ok_or("Private data")?)
        .join("remmina/profile.remmina");
    fs::create_dir_all(profile.parent().ok_or("Profile parent")?)?;
    let mut f = Harness {
        o,
        env: values,
        out,
        private,
        profile,
        bus,
        observer: None,
        keyboard: None,
        guard,
        password,
        children: vec![child],
        clients: vec![],
        logs: vec![],
        remote_display: None,
        remote_ipc: None,
    };
    let result = super::services::run(&mut f, random);
    let _ = f.client_stop();
    if let Some(mut keyboard) = f.keyboard.take() {
        keyboard.close()?;
    }
    for index in (0..f.children.len()).rev() {
        f.stop(index)?;
    }
    let audit = f.guard.audit(&f.out);
    audit?;
    result.map_err(|error| fail(f.guard.redact(&error.to_string())))
}
