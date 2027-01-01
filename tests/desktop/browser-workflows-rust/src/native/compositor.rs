use super::*;

impl Native {
    pub(super) fn start_bus(&mut self) -> Result<()> {
        self.env.insert(
            "DBUS_SYSTEM_BUS_ADDRESS".into(),
            format!("unix:path={}/no-system-bus", self.runtime.display()),
        );
        let config = self.out.join("bus.conf");
        fs::write(
            &config,
            format!(
                "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                    own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
                self.runtime.display()
            ),
        )?;
        let log = File::create(self.out.join("bus.log"))?;
        let mut process = self.command("dbus-daemon");
        process
            .args([
                "--nofork",
                "--print-address=1",
                &format!("--config-file={}", config.display()),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::from(log));
        crate::session::isolate(&mut process);
        let mut child = process.spawn()?;
        let stdout = child.stdout.take().ok_or("bus stdout")?;
        let mut poll = libc::pollfd {
            fd: stdout.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        ensure(
            // SAFETY: The single pollfd borrows the live stdout descriptor for this call.
            unsafe { libc::poll(&mut poll, 1, 5000) } > 0,
            "Private bus failed to start",
        )?;
        let mut reader = BufReader::new(stdout);
        let mut address = String::new();
        reader.read_line(&mut address)?;
        ensure(
            address.starts_with("unix:"),
            "Private bus did not publish an address",
        )?;
        self.env
            .insert("DBUS_SESSION_BUS_ADDRESS".into(), address.trim().into());
        self.processes.push(Managed(child));
        Ok(())
    }
    pub(super) fn start_sway(&mut self) -> Result<()> {
        let config = self.runtime.join("sway.conf");
        fs::write(
            &config,
            "include /source/res/lumen-desktop/sway.conf\noutput HEADLESS-1 resolution 1400x1000\nxwayland \
                disable\nseat seat0 fallback true\nfocus_follows_mouse no\n",
        )?;
        self.configure_sway();
        self.launch(
            &[
                self.opt.sway.display().to_string(),
                "--unsupported-gpu".into(),
                "-d".into(),
                "-c".into(),
                config.display().to_string(),
            ],
            "sway.log",
        )?;
        let runtime = self.runtime.clone();
        let socket = wait("compositor IPC", Duration::from_secs(15), || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .find(|path| {
                    path.file_name().is_some_and(|name| {
                        name.to_string_lossy().starts_with("sway-ipc")
                            && name.to_string_lossy().ends_with(".sock")
                    })
                }))
        })?;
        let wayland = wait("private display", Duration::from_secs(15), || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .find(|name| name.starts_with("wayland-") && !name.ends_with(".lock")))
        })?;
        self.env
            .insert("SWAYSOCK".into(), socket.display().to_string());
        self.env.insert("WAYLAND_DISPLAY".into(), wayland);
        Ok(())
    }
    pub(super) fn configure_sway(&mut self) {
        self.env.insert("WLR_BACKENDS".into(), "headless".into());
        self.env.insert(
            "WLR_RENDERER".into(),
            if self.opt.effects { "gles2" } else { "pixman" }.into(),
        );
        self.env.insert(
            "WLR_RENDERER_FORCE_SOFTWARE".into(),
            if self.opt.effects { "1" } else { "0" }.into(),
        );
        for (key, value) in [
            ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
            ("LIBGL_ALWAYS_SOFTWARE", "1"),
            ("WLR_LIBINPUT_NO_DEVICES", "1"),
            ("QT_QPA_PLATFORM", "wayland"),
            ("QT_QPA_PLATFORMTHEME", "generic"),
            ("LANG", "en_GB.UTF-8"),
            ("GSETTINGS_BACKEND", "memory"),
        ] {
            self.env.insert(key.into(), value.into());
        }
        for key in ["DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK"] {
            self.env.remove(key);
        }
    }
}
