use super::*;
impl Fixture {
    fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut cmd = Command::new(program);
        cmd.args(args).env_clear().envs(&self.env);
        cmd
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
        let mut cmd = self.command(program, args);
        cmd.stdout(log.try_clone()?).stderr(log);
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
    pub fn stop(&mut self, index: usize) {
        self.processes[index].stop();
    }
    pub fn start_sway(&mut self) -> Result<()> {
        let source = fs::read_to_string(self.options.source.join("res/lumen-desktop/sway.conf"))?;
        let config = self.options.output.join("sway.conf");
        fs::write(
            &config,
            format!(
                "output * resolution 1920x1080\ndefault_border normal 1\ndefault_floating_border normal 1\n{source}"
            ),
        )?;
        let sway = self.options.sway.display().to_string();
        self.launch(
            &sway,
            &[
                "--unsupported-gpu",
                "-c",
                config.to_str().ok_or("Sway config")?,
            ],
            "sway",
            false,
        )?;
        wait_true("private Sway", || {
            Ok(first_file(&self.runtime, "sway-ipc", false)?.is_some())
        })?;
        self.env.insert(
            "SWAYSOCK".into(),
            first_file(&self.runtime, "sway-ipc", false)?
                .ok_or("Sway socket")?
                .display()
                .to_string(),
        );
        self.env.insert(
            "WAYLAND_DISPLAY".into(),
            first_file(&self.runtime, "wayland-", true)?
                .ok_or("Wayland display")?
                .file_name()
                .ok_or("Display name")?
                .to_string_lossy()
                .into_owned(),
        );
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
