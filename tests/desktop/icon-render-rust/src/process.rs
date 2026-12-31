use super::*;
impl Fixture {
    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut c = Command::new(program);
        c.env_clear().envs(&self.env);
        c
    }
    fn launch(
        &mut self,
        program: impl AsRef<std::ffi::OsStr>,
        args: &[&str],
        log: &str,
    ) -> Result<()> {
        let mut c = self.command(program);
        let logfile = File::create(self.opt.output.join(log))?;
        c.args(args).stdout(Stdio::from(logfile.try_clone()?));
        c.stderr(Stdio::from(logfile));
        unsafe {
            c.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        let p = c.spawn()?;
        self.processes.push(Managed(p));
        Ok(())
    }
    pub(super) fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        let out = self.command(program).args(args).output()?;
        require(
            out.status.success(),
            format!(
                "{program} {:?}: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            ),
        )?;
        Ok(String::from_utf8(out.stdout)?.trim().to_string())
    }
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut a = vec![
            "-p",
            self.shell.to_str().ok_or("shell path")?,
            "ipc",
            "call",
            "desktop",
            method,
        ];
        a.extend(args);
        self.call("quickshell", &a)
    }
    pub(super) fn grid(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut a = vec![
            "-p",
            self.qml.to_str().ok_or("qml path")?,
            "ipc",
            "call",
            "icons",
            method,
        ];
        a.extend(args);
        self.call("quickshell", &a)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.grid("state", &[])?)?)
    }
    pub(super) fn appearance(&self, dark: bool, style: &str) -> Result<()> {
        let palette: Value = serde_json::from_str(&text(
            &self
                .shell
                .parent()
                .ok_or("asset parent")?
                .join("appearance/palette.json"),
        )?)?;
        let mode = if dark { "dark" } else { "light" };
        let target = self.opt.output.join("appearance.json");
        let tmp = self.opt.output.join("appearance.tmp");
        write_json(
            &tmp,
            &json!({"font":palette["font"],"palette":palette[mode],"preferences":{"mode":mode,"iconAppearance":style,
                        "dockMagnification":true,"reduceMotion":false}}),
        )?;
        fs::rename(tmp, target)?;
        Ok(())
    }
    pub(super) fn start(&mut self) -> Result<()> {
        self.appearance(false, "auto")?;
        let config = self.opt.output.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 1440x1000\noutput * bg #29445b solid_color\nxwayland disable\ndefault_border \
                none\nfor_window [title=\"^Icon catalogue$\"] floating enable\n",
        )?;
        self.launch(
            &self.opt.sway.clone(),
            &[
                "--unsupported-gpu",
                "-c",
                config.to_str().ok_or("config path")?,
            ],
            "sway.log",
        )?;
        self.wait_for_display()?;
        let shell_path = self.shell.to_string_lossy().into_owned();
        self.launch("quickshell", &["-p", &shell_path].as_slice(), "shell.log")?;
        wait("shell status", || {
            Ok(serde_json::from_str::<Value>(&self.ipc("status", &[])?).ok())
        })?;
        let qml_path = self.qml.to_string_lossy().into_owned();
        self.launch("quickshell", &["-p", &qml_path].as_slice(), "grid.log")?;
        wait("grid items", || {
            Ok((self.state()?["items"]
                .as_array()
                .is_some_and(|v| !v.is_empty()))
            .then_some(()))
        })?;
        Ok(())
    }
}
impl Fixture {
    fn wait_for_display(&mut self) -> Result<()> {
        let sock = wait("Sway socket", || {
            Ok(fs::read_dir(&self.runtime)?
                .filter_map(|v| v.ok())
                .map(|v| v.file_name().to_string_lossy().to_string())
                .find(|v| v.starts_with("sway-ipc") && v.ends_with(".sock")))
        })?;
        let wayland = wait("Wayland socket", || {
            Ok(fs::read_dir(&self.runtime)?
                .filter_map(|v| v.ok())
                .map(|v| v.file_name().to_string_lossy().to_string())
                .find(|v| v.starts_with("wayland-") && !v.ends_with(".lock")))
        })?;
        self.env.insert(
            "SWAYSOCK".into(),
            self.runtime.join(sock).display().to_string(),
        );
        self.env.insert("WAYLAND_DISPLAY".into(), wayland);
        Ok(())
    }
}
