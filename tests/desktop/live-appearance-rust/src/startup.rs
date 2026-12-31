use super::*;
impl Fixture {
    pub(super) fn new(options: Options) -> Result<Self> {
        let launcher = immutable(&options.launcher)?;
        let sway = immutable(&options.sway)?;
        let appearance = immutable(&options.appearance)?;
        require(!options.output.exists(), "Fresh output directory required")?;
        fs::create_dir_all(&options.output)?;
        fs::set_permissions(&options.output, fs::Permissions::from_mode(0o700))?;
        let output = fs::canonicalize(options.output)?;
        let private = PrivateRoot::new()?;
        let mut values = environment(&launcher, &private)?;
        let bus = private_bus(&private, &mut values, &output)?;
        let (palettes, scene) = scene(&mut values, &output)?;
        let mut fixture = Self {
            output,
            _private: private,
            values,
            appearance,
            palettes,
            scene,
            processes: vec![Managed(bus)],
        };
        fixture.start(&sway)?;
        Ok(fixture)
    }
    fn start(&mut self, sway: &Path) -> Result<()> {
        self.theme("light")?;
        let sway_config = self.output.join("sway.conf");
        fs::write(
            &sway_config,
            "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfor_window [all] floating enable, border \
                pixel 0\n",
        )?;
        self.launch(
            sway,
            &[
                "--unsupported-gpu",
                "-c",
                sway_config.to_str().ok_or("Sway config path invalid")?,
            ],
            "sway.log",
        )?;
        let runtime = PathBuf::from(&self.values["XDG_RUNTIME_DIR"]);
        let sock = wait("compositor IPC", || first_file(&runtime, "sway-ipc", ""))?;
        self.values
            .insert("SWAYSOCK".into(), sock.display().to_string());
        let display = wait("private display", || {
            first_file(&runtime, "wayland-", ".lock")
        })?;
        self.values.insert(
            "WAYLAND_DISPLAY".into(),
            display
                .file_name()
                .ok_or("Wayland name missing")?
                .to_string_lossy()
                .into_owned(),
        );
        let quickshell = program("quickshell", &self.values)?;
        let scene = self.scene.display().to_string();
        self.launch(&quickshell, &["-p", &scene], "shell.log")?;
        wait("initial appearance state", || {
            Ok(self
                .state()
                .ok()
                .is_some_and(|state| {
                    state["background"]
                        .as_str()
                        .is_some_and(|value| !value.is_empty())
                })
                .then_some(()))
        })?;
        Ok(())
    }
}
fn environment(launcher: &Path, private: &PrivateRoot) -> Result<Environment> {
    let mut values = launcher_environment(launcher)?;
    values.insert("HOME".into(), private.0.display().to_string());
    values.insert("XDG_RUNTIME_DIR".into(), private.0.display().to_string());
    values.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", private.0.display()),
    );
    for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
        let path = private.0.join(key.to_lowercase());
        fs::create_dir(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        values.insert(format!("XDG_{key}_HOME"), path.display().to_string());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
    ] {
        values.insert(key.into(), value.into());
    }
    Ok(values)
}
fn private_bus(private: &PrivateRoot, values: &mut Environment, output: &Path) -> Result<Child> {
    let config = private.0.join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth><policy \
                context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow \
                own=\"*\"/></policy></busconfig>",
            private.0.display()
        ),
    )?;
    let bus_log = File::create(output.join("bus.log"))?;
    let mut bus = Command::new(program("dbus-daemon", &*values)?)
        .arg("--nofork")
        .arg("--print-address=1")
        .arg(format!("--config-file={}", config.display()))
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
fn scene(values: &mut Environment, output: &Path) -> Result<(Value, PathBuf)> {
    let palettes: Value = serde_json::from_slice(&fs::read(
        env::current_dir()?.join("res/lumen-desktop/appearance/palette.json"),
    )?)?;
    values.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        output.join("appearance.json").display().to_string(),
    );
    let source = env::current_exe()?
        .parent()
        .ok_or("Executable parent missing")?
        .parent()
        .ok_or("Package root missing")?
        .join("share/lumen-live-appearance-fixture/fixture.qml");
    let scene = output.join("shell.qml");
    fs::copy(source, &scene)?;
    copy_tree(
        &env::current_dir()?.join("res/lumen-desktop"),
        &output.join("assets"),
    )?;
    Ok((palettes, scene))
}
