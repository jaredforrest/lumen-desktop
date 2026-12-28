use super::*;

impl Fixture {
    fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut command = Command::new(program);
        command.args(args).env_clear().envs(&self.env);
        command
    }
    pub fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        let output = self.command(program, args).output()?;
        if !output.status.success() {
            return Err(fail(format!(
                "{program} {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
    pub fn launch(
        &mut self,
        program: &str,
        args: &[&str],
        name: &str,
        pipe: bool,
    ) -> Result<usize> {
        let log = File::create(self.options.output.join(format!("{name}.log")))?;
        let mut command = self.command(program, args);
        command.stdout(log.try_clone()?).stderr(log);
        if pipe {
            command.stdin(Stdio::piped());
        }
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        self.processes.push(Managed(command.spawn()?));
        Ok(self.processes.len() - 1)
    }
    pub fn start(&mut self, config: &str, keyboard_delay: &str) -> Result<()> {
        let jobs = self
            .env
            .get("LUMEN_FILE_JOBS_BIN")
            .ok_or("Missing packaged file jobs")?
            .clone();
        self.launch(&jobs, &["serve"], "file-jobs", false)?;
        wait_true("private file jobs", || {
            Ok(self.runtime.join("lumen-file-operations.sock").exists())
        })?;
        let sway_config = self.options.output.join("sway.conf");
        fs::write(&sway_config, config)?;
        let sway = self.options.sway.display().to_string();
        self.launch(
            &sway,
            &[
                "--unsupported-gpu",
                "-c",
                sway_config.to_str().ok_or("Sway config path")?,
            ],
            "sway",
            false,
        )?;
        wait_true("private compositor", || {
            Ok(first_file(&self.runtime, "sway-ipc", false)?.is_some())
        })?;
        self.env.insert(
            "SWAYSOCK".into(),
            first_file(&self.runtime, "sway-ipc", false)?
                .ok_or("Missing compositor socket")?
                .display()
                .to_string(),
        );
        self.env.insert(
            "WAYLAND_DISPLAY".into(),
            first_file(&self.runtime, "wayland-", true)?
                .ok_or("Missing display")?
                .file_name()
                .ok_or("Missing display name")?
                .to_string_lossy()
                .into_owned(),
        );
        let pointer = self.options.pointer.display().to_string();
        let index = self.launch(&pointer, &["pointer", "move", "0", "0"], "pointer", true)?;
        self.pointer = Some(index);
        self.launch("wtype", &["-s", keyboard_delay], "keyboard", false)?;
        pause(300);
        Ok(())
    }
    pub fn pointer(&mut self, command: &str) -> Result<()> {
        let index = self.pointer.ok_or("Pointer missing")?;
        let pipe = self.processes[index]
            .0
            .stdin
            .as_mut()
            .ok_or("Pointer pipe missing")?;
        pipe.write_all(command.as_bytes())?;
        pipe.flush()?;
        Ok(())
    }
    pub fn ipc(&self, qml: &Path, target: &str, method: &str, args: &[&str]) -> Result<String> {
        let mut all = vec![
            "-p",
            qml.to_str().ok_or("QML path")?,
            "ipc",
            "call",
            target,
            method,
        ];
        all.extend(args);
        self.call("quickshell", &all)
    }
    pub fn state(&self, qml: &Path, target: &str) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc(
            qml,
            target,
            "status",
            &[],
        )?)?)
    }
    pub fn sway(&self, args: &[&str]) -> Result<String> {
        self.call("swaymsg", args)
    }
    pub fn cursor(&self, x: i64, y: i64) -> Result<()> {
        self.sway(&[
            "seat",
            "seat0",
            "cursor",
            "set",
            &x.to_string(),
            &y.to_string(),
        ])?;
        Ok(())
    }
    pub fn screenshot(&self, name: &str, include_cursor: bool) -> Result<()> {
        let path = self.options.output.join(name);
        let value = path.to_str().ok_or("Screenshot path")?;
        if include_cursor {
            self.call(env!("LUMEN_FIXTURE_GRIM"), &["-c", value])?;
        } else {
            self.call(env!("LUMEN_FIXTURE_GRIM"), &[value])?;
        }
        Ok(())
    }
    pub fn key(&self, name: &str) -> Result<()> {
        self.call("wtype", &["-k", name])?;
        Ok(())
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
