use super::*;

impl Fixture {
    pub(super) fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut command = Command::new(program);
        command.args(args).env_clear().envs(&self.env);
        command
    }
    pub(super) fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        let output = self.command(program, args).output()?;
        if !output.status.success() {
            return Err(fail(format!(
                "{program} {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
    pub(super) fn launch(
        &mut self,
        program: &str,
        args: &[&str],
        log: &str,
        pipe: bool,
    ) -> Result<usize> {
        let file = File::create(self.options.output.join(log))?;
        let mut cmd = self.command(program, args);
        cmd.stdout(file.try_clone()?).stderr(file);
        if pipe {
            cmd.stdin(Stdio::piped());
        }
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        self.processes.push(Managed(cmd.spawn()?));
        Ok(self.processes.len() - 1)
    }
}

impl Fixture {
    pub(super) fn start_sway(&mut self) -> Result<()> {
        let config = self.options.output.join("sway.conf");
        let config_text = format!(
            "output HEADLESS-1 resolution 800x600 position 0 0\noutput HEADLESS-2 resolution 640x480 position 800 \
                0\nxwayland disable\nfor_window [title=\"Fullscreen Input Probe\"] floating enable, move container to \
                output HEADLESS-1\nbindsym Mod4+m exec quickshell -p '{}' ipc call fullscreenMenuAudit keyboardMenu\n",
            self.qml.display().to_string().replace('\'', "'\\''")
        );
        fs::write(&config, config_text)?;
        let sway = self.options.sway.display().to_string();
        self.launch(
            &sway,
            &[
                "--unsupported-gpu",
                "-c",
                config.to_str().ok_or("Config path")?,
            ],
            "sway.log",
            false,
        )?;
        wait_true("compositor socket", || {
            Ok(first_file(&self.runtime, "sway-ipc", false)?.is_some())
        })?;
        self.env.insert(
            "SWAYSOCK".into(),
            first_file(&self.runtime, "sway-ipc", false)?
                .ok_or("Missing Sway socket")?
                .display()
                .to_string(),
        );
        wait_true("Wayland display", || {
            Ok(first_file(&self.runtime, "wayland-", true)?.is_some())
        })?;
        self.env.insert(
            "WAYLAND_DISPLAY".into(),
            first_file(&self.runtime, "wayland-", true)?
                .ok_or("Missing display")?
                .file_name()
                .ok_or("Display name")?
                .to_string_lossy()
                .into_owned(),
        );
        Ok(())
    }
}

impl Fixture {
    pub(super) fn start(&mut self) -> Result<()> {
        self.start_sway()?;
        self.launch("wtype", &["-s", "120000"], "keyboard.log", false)?;
        let pointer_tool = self.options.pointer.display().to_string();
        self.pointer = Some(self.launch(
            &pointer_tool,
            &["pointer", "move", "0", "0"],
            "pointer.log",
            true,
        )?);
        self.pointer_command("m 0.5 0.5")?;
        let qml = self.qml.display().to_string();
        self.launch("quickshell", &["-p", &qml], "shell.log", false)?;
        wait_true("two menu bars", || {
            Ok(self.state()?["available"] == true
                && self.state()?["bars"]
                    .as_array()
                    .is_some_and(|bars| bars.len() == 2))
        })?;
        let client = self.client.display().to_string();
        self.launch("quickshell", &["-p", &client], "client.log", false)?;
        wait_true("native client", || Ok(self.native().is_ok()))?;
        Ok(())
    }
}
