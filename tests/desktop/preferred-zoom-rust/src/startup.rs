use super::*;

impl Fixture {
    pub(super) fn bus(&mut self) -> Result<()> {
        let bus = self.opt.output.join("bus.conf");
        let address = "unix:path=/run/fixture/preferred-zoom-bus";
        fs::write(
            &bus,
            format!(
                "<busconfig><type>session</type><listen>{address}</listen><auth>EXTERNAL</auth><policy context=\"default\"><allow own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>"
            ),
        )?;
        self.env.insert(
            "DBUS_SYSTEM_BUS_ADDRESS".into(),
            "unix:path=/run/fixture/no-system-bus".into(),
        );
        self.launch(
            "dbus-daemon",
            &["--nofork", &format!("--config-file={}", bus.display())],
            "bus.log",
            false,
        )?;
        wait("private bus", || {
            Ok(Path::new("/run/fixture/preferred-zoom-bus")
                .exists()
                .then_some(()))
        })?;
        self.env
            .insert("DBUS_SESSION_BUS_ADDRESS".into(), address.into());
        Ok(())
    }
}

impl Fixture {
    pub(super) fn compositor(&mut self) -> Result<()> {
        let sway = self.opt.sway.display().to_string();
        let config = self.opt.output.join("sway.conf");
        self.launch(
            &sway,
            &["-d", "--unsupported-gpu", "-c", string_path(&config)?],
            "compositor.log",
            false,
        )?;
        let runtime = PathBuf::from(self.env.get("XDG_RUNTIME_DIR").ok_or("Runtime absent")?);
        let sock = wait("compositor socket", || first_file(&runtime, "sway-ipc"))?;
        self.env
            .insert("SWAYSOCK".into(), sock.display().to_string());
        let display = wait("Wayland display", || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|e| e.ok())
                .find(|e| {
                    e.file_name().to_string_lossy().starts_with("wayland-")
                        && !e.file_name().to_string_lossy().ends_with(".lock")
                })
                .map(|e| e.file_name().to_string_lossy().into_owned()))
        })?;
        self.env.insert("WAYLAND_DISPLAY".into(), display);
        ensure(
            serde_json::from_str::<Value>(&self.call("swaymsg", &["-r", "-t", "get_version"])?)?
                ["native_preferred_zoom"]
                == true,
            "Compositor lacks native preferred Zoom",
        )?;
        Ok(())
    }
}

impl Fixture {
    pub(super) fn start(&mut self) -> Result<()> {
        self.bus()?;

        self.compositor()?;

        self.ipc("lumen_window margins disable")?;
        self.ipc("focus output HEADLESS-1")?;
        let qml = self.qml.display().to_string();
        let owner = self.launch("quickshell", &["-p", &qml], "subject.log", false)?;
        self.owner_index = Some(owner);
        let node = wait("owned subject", || self.subject())?;
        self.cid = integer(&node["id"])?;
        self.owner_pid = self.processes[owner].0.id() as i64;
        ensure(node["pid"] == self.owner_pid, "Subject PID differs")?;
        self.identity = format!(
            "[con_id={} pid={} app_id=\"^org[.]quickshell$\" title=\"^Preferred Zoom Fixture$\"] ",
            self.cid, self.owner_pid
        );
        Ok(())
    }
}
