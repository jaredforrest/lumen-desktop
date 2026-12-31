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
    pub(super) fn start(&mut self) -> Result<()> {
        let config = self.options.output.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 1280x900 position 0 0\noutput HEADLESS-2 resolution 1280x900 position 1280 \
                0\nxwayland disable\nfocus_follows_mouse no\nfor_window [all] floating enable, border pixel 0\n",
        )?;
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
        wait_true("private compositor", || {
            Ok(first_file(&self.runtime, "sway-ipc", false)?.is_some())
        })?;
        self.env.insert(
            "SWAYSOCK".into(),
            first_file(&self.runtime, "sway-ipc", false)?
                .ok_or("Missing Sway socket")?
                .display()
                .to_string(),
        );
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
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut argv = vec![
            "-p",
            self.qml.to_str().ok_or("QML path")?,
            "ipc",
            "call",
            "widgetAudit",
            method,
        ];
        argv.extend(args);
        self.call("quickshell", &argv)
    }
    pub(super) fn state(&self) -> Result<Value> {
        let value: Value = serde_json::from_str(&self.ipc("state", &[])?)?;
        save(&self.options.output.join("last-state.json"), &value)?;
        Ok(value)
    }
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn pointer(&mut self, value: &str) -> Result<()> {
        let index = self.pointer.ok_or("Missing pointer")?;
        let pipe = self.processes[index]
            .0
            .stdin
            .as_mut()
            .ok_or("Missing pointer pipe")?;
        pipe.write_all(value.as_bytes())?;
        pipe.flush()?;
        pause(120);
        Ok(())
    }
    pub(super) fn cursor(&mut self, x: i64, y: i64) -> Result<()> {
        self.call(
            "swaymsg",
            &[
                "seat",
                "seat0",
                "cursor",
                "set",
                &x.to_string(),
                &y.to_string(),
            ],
        )?;
        self.pointer("m 0.5 0.5\n")
    }
    pub(super) fn click(&mut self, x: i64, y: i64) -> Result<()> {
        self.cursor(x, y)?;
        self.pointer("p\n")?;
        self.pointer("r\n")
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.call("wtype", args)?;
        pause(120);
        Ok(())
    }
    pub(super) fn screenshot(&self, name: &str) -> Result<()> {
        self.call(
            "grim",
            &[self
                .options
                .output
                .join(name)
                .to_str()
                .ok_or("Screenshot path")?],
        )?;
        Ok(())
    }
    pub(super) fn stop(&mut self, index: usize) {
        self.processes[index].stop();
    }
    pub(super) fn kill(&mut self, index: usize) {
        self.processes[index].kill();
    }
}
fn first_file(root: &Path, prefix: &str, exclude_lock: bool) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|row| row.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let text = name.to_string_lossy();
                text.starts_with(prefix) && (!exclude_lock || !text.ends_with(".lock"))
            })
        }))
}
