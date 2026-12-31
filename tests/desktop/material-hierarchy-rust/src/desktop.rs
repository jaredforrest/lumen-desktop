use super::*;
impl Fixture {
    pub(super) fn theme(&mut self, mode: &str) -> Result<()> {
        let value = json!({"font":self.palette["font"],"palette":self.palette[mode],
                "preferences":{"mode":mode,"reduceMotion":true,"reduceTransparency":false,"dockAutoHide":false}});
        let pending = self.appearance.with_extension("pending");
        save(&pending, &value)?;
        fs::rename(pending, &self.appearance)?;
        Ok(())
    }
    pub(super) fn cmd(&self, program: &str, args: &[&str]) -> Command {
        let mut c = Command::new(program);
        c.args(args).env_clear().envs(&self.env);
        c
    }
    pub(super) fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        let output = self.cmd(program, args).output()?;
        ensure(
            output.status.success(),
            format!(
                "{program} {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
    pub(super) fn launch(&mut self, program: &str, args: &[&str], log: &str) -> Result<usize> {
        let file = File::create(self.opt.output.join(log))?;
        let mut c = self.cmd(program, args);
        c.stdout(file.try_clone()?).stderr(file);
        unsafe {
            c.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        self.processes.push(Managed(c.spawn()?));
        Ok(self.processes.len() - 1)
    }
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut argv = vec![
            "-p",
            s(&self.qml)?,
            "ipc",
            "call",
            "materialHierarchy",
            method,
        ];
        argv.extend(args);
        self.call("quickshell", &argv)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("state", &[])?)?)
    }
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn native(&self, title: &str) -> Result<Option<Value>> {
        let tree = self.tree()?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all
            .into_iter()
            .find(|v| v["name"] == title && v["app_id"] == "org.quickshell")
            .cloned())
    }
    pub(super) fn capture(&self, name: &str) -> Result<Raster> {
        let path = self.opt.output.join(name);
        self.call("grim", &[s(&path)?])?;
        Raster::read(&path)
    }
    pub(super) fn start(&mut self) -> Result<Value> {
        self.bus()?;
        let config = self.opt.output.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 1600x1000\noutput * bg #29445b solid_color\nxwayland disable\nfor_window [all] floating enable, border pixel 0, move position 70 70\n",
        )?;
        let sway = self.opt.sway.display().to_string();
        self.launch(
            &sway,
            &["-d", "--unsupported-gpu", "-c", s(&config)?],
            "compositor.log",
        )?;
        let runtime = PathBuf::from(self.env.get("XDG_RUNTIME_DIR").ok_or("Runtime missing")?);
        let socket = wait("private compositor", || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .find(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with("sway-ipc"))
                }))
        })?;
        self.env
            .insert("SWAYSOCK".into(), socket.display().to_string());
        let display = wait("private display", || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .find(|n| n.starts_with("wayland-") && !n.ends_with(".lock")))
        })?;
        self.env.insert("WAYLAND_DISPLAY".into(), display);
        let qml = self.qml.display().to_string();
        self.launch("quickshell", &["-p", &qml], "shell.log")?;
        wait("owned material fixture IPC ready", || {
            self.state().map(Some)
        })?;
        let outputs: Value =
            serde_json::from_str(&self.call("swaymsg", &["-r", "-t", "get_outputs"])?)?;
        outputs
            .as_array()
            .and_then(|rows| {
                rows.iter()
                    .find(|r| r["active"] == true && r["name"] == "HEADLESS-1")
            })
            .map(|r| r["rect"].clone())
            .ok_or_else(|| fail("Active output missing"))
    }
}
impl Fixture {
    fn bus(&mut self) -> Result<()> {
        let bus = self.opt.output.join("bus.conf");
        let address = "unix:path=/run/fixture/material-bus";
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
        )?;
        wait("private bus", || {
            Ok(Path::new("/run/fixture/material-bus")
                .exists()
                .then_some(()))
        })?;
        self.env
            .insert("DBUS_SESSION_BUS_ADDRESS".into(), address.into());
        Ok(())
    }
}
