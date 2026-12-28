use super::*;

impl Native {
    pub(super) fn new(opt: Options) -> Result<Self> {
        let out = opt.output.clone();
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let env = env::vars().collect();
        Ok(Self {
            opt,
            env,
            out,
            runtime,
            processes: Vec::new(),
            server: None,
            browser: None,
            keyboard: None,
            pointer: None,
            a11y: None,
            profile: PathBuf::new(),
            downloads: PathBuf::new(),
            version: Value::Null,
            inventory: Inventory::new(Value::Null)?,
            target: Value::Null,
            session: String::new(),
            main: Value::Null,
            checks: Vec::new(),
            command: Vec::new(),
            chooser_mapped: BTreeMap::new(),
            portal_facts: None,
            keyboard_route_active: false,
        })
    }
    pub(super) fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut command = Command::new(program);
        command.env_clear().envs(&self.env);
        command
    }
    pub(super) fn launch(&mut self, command: &[String], log: &str) -> Result<u32> {
        let file = File::create(self.out.join(log))?;
        let mut proc = self.command(&command[0]);
        proc.args(&command[1..])
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file));
        unsafe {
            proc.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        let child = proc.spawn()?;
        let pid = child.id();
        self.processes.push(Managed(child));
        Ok(pid)
    }
    pub(super) fn call(&self, command: &[String]) -> Result<String> {
        let output = self.command(&command[0]).args(&command[1..]).output()?;
        ensure(
            output.status.success(),
            format!(
                "{}: {}",
                command[0],
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().into())
    }
    pub(super) fn swaymsg(&self, args: &[&str]) -> Result<Value> {
        let bin = self.opt.sway.parent().ok_or("sway parent")?.join("swaymsg");
        let command = std::iter::once(bin.display().to_string())
            .chain(args.iter().map(|v| (*v).to_string()))
            .collect::<Vec<_>>();
        Ok(serde_json::from_str(&self.call(&command)?)?)
    }
    pub(super) fn capture(&self, name: &str) -> Result<()> {
        self.call(&["grim".into(), self.out.join(name).display().to_string()])?;
        Ok(())
    }
}
