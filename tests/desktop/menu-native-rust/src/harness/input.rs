use super::*;
impl Fixture {
    pub fn call(&self, command: &str, args: &[&str]) -> Result<String> {
        let program = resolve(
            Path::new(command),
            self.vars.get("PATH").ok_or("PATH missing")?,
        )?;
        let result = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.vars)
            .output()?;
        require(
            result.status.success(),
            format!(
                "{command} {args:?}: {}",
                String::from_utf8_lossy(&result.stderr)
            ),
        )?;
        Ok(String::from_utf8(result.stdout)?.trim().to_owned())
    }
    pub fn launch(
        &mut self,
        program: &Path,
        args: &[&str],
        log: &str,
        pipe: bool,
    ) -> Result<usize> {
        let program = resolve(program, self.vars.get("PATH").ok_or("PATH missing")?)?;
        self.processes.push(Managed::launch(
            &program,
            args,
            &self.vars,
            &self.options.output.join(log),
            pipe,
        )?);
        Ok(self.processes.len() - 1)
    }
    pub fn stop(&mut self, index: usize) -> Result<()> {
        self.processes[index].stop()
    }
    pub fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut words = vec![
            "-p",
            self.shell.to_str().ok_or("Shell path UTF-8")?,
            "ipc",
            "call",
            "menuAudit",
            method,
        ];
        words.extend_from_slice(args);
        self.call("quickshell", &words)
    }
    pub fn state(&self) -> Result<Value> {
        let value: Value = serde_json::from_str(&self.ipc("status", &[])?)?;
        save(&self.options.output.join("last-state.json"), &value)?;
        Ok(value)
    }
    pub fn files_state(&self) -> Result<Value> {
        let value: Value = serde_json::from_str(&self.ipc("filesStatus", &[])?)?;
        save(&self.options.output.join("last-files-state.json"), &value)?;
        Ok(value)
    }
    pub fn key(&self, keys: &[&str]) -> Result<()> {
        self.call("wtype", keys)?;
        pause(120);
        Ok(())
    }
    pub fn pointer_command(&mut self, value: &str) -> Result<()> {
        let stdin = self.processes[self.pointer]
            .0
            .stdin
            .as_mut()
            .ok_or("Pointer stdin missing")?;
        writeln!(stdin, "{value}")?;
        stdin.flush()?;
        pause(120);
        Ok(())
    }
    pub fn point(&mut self, reference: &Reference) -> Result<()> {
        let component = Proxy::new(
            &self.a11y,
            reference.0.as_str(),
            reference.1.as_str(),
            "org.a11y.atspi.Component",
        )?;
        let (x, y, width, height): (i32, i32, i32, i32) =
            component.call("GetExtents", &(0_i32,))?;
        require(width > 0 && height > 0, "AT-SPI row has no extent")?;
        self.call(
            "swaymsg",
            &[
                "seat",
                "seat0",
                "cursor",
                "set",
                &(x + width / 2).to_string(),
                &(y + height / 2).to_string(),
            ],
        )?;
        self.pointer_command("m 0.5 0.5")
    }
    pub fn open_menu(&self, name: &str, app: &str) -> Result<()> {
        self.call("swaymsg", &[&format!("[app_id=\"{app}\"]"), "focus"])?;
        wait_true("native focus and installed bridge watcher", || {
            let state = self.state()?;
            Ok(state["active"] == app
                && state["filesContext"] == false
                && state["bridge"]["appName"] == app
                && state["bridge"]["windowId"].as_u64().unwrap_or(0) > 0)
        })?;
        self.ipc("open", &[name])?;
        wait_true("menu open", || Ok(self.state()?["menu"] == name))?;
        self.ipc("clear", &[])?;
        Ok(())
    }
    pub fn client(&mut self, app: &str) -> Result<usize> {
        let executable = env::current_exe()?;
        let capture = self.options.output.join(format!("{app}-input.txt"));
        let index = self.launch(
            Path::new("foot"),
            &[
                &format!("--app-id={app}"),
                &format!("--title={app}"),
                "-e",
                executable.to_str().unwrap(),
                "capture-input",
                capture.to_str().unwrap(),
            ],
            &format!("{app}.log"),
            false,
        )?;
        wait_true(app, || {
            Ok(self.state()?["windows"]
                .as_array()
                .is_some_and(|windows| windows.iter().any(|window| window["app"] == app)))
        })?;
        Ok(index)
    }
}
