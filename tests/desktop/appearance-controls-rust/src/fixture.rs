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
                "{program} {:?}: {}",
                args,
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
    pub(super) fn launch(&mut self, program: &str, args: &[&str], name: &str) -> Result<usize> {
        let log = File::create(self.options.output.join(format!("{name}.log")))?;
        let mut command = self.command(program, args);
        command.stdout(log.try_clone()?).stderr(log);
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        self.procs.push(Process(command.spawn()?));
        Ok(self.procs.len() - 1)
    }
    pub(super) fn ipc(&self, args: &[&str]) -> Result<String> {
        let qml = self.qml.to_str().ok_or("Non-UTF8 QML path")?;
        let mut all = vec!["-p", qml, "ipc", "call", "test"];
        all.extend(args);
        self.call("quickshell", &all)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc(&["state"])?)?)
    }
    pub(super) fn screenshot(&self, name: &str) -> Result<()> {
        self.call(
            "grim",
            &[self
                .options
                .output
                .join(name)
                .to_str()
                .ok_or("Non-UTF8 output path")?],
        )?;
        Ok(())
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.call("wtype", args)?;
        Ok(())
    }
    pub(super) fn focus_key(&self, method: &str, keys: &[&str]) -> Result<()> {
        let mut args = vec!["-s", "400"];
        args.extend(keys);
        let mut process = self.command("wtype", &args).spawn()?;
        pause(150);
        self.ipc(&[method])?;
        require(process.wait()?.success(), "Physical keyboard input failed")?;
        pause(100);
        Ok(())
    }
}
