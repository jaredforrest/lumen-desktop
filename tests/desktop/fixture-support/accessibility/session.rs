use super::*;

impl Harness {
    pub(super) fn new(opt: Opt) -> Result<Self> {
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let env = env::vars().collect();
        Ok(Self {
            opt,
            env,
            runtime,
            processes: Vec::new(),
            a11y: None,
            rt: Builder::new_current_thread().enable_all().build()?,
        })
    }
    pub(super) fn launcher_env(&mut self) -> Result<()> {
        let output = Command::new(&self.opt.launcher)
            .arg("--print-env0")
            .env_clear()
            .envs(&self.env)
            .output()?;
        ensure(output.status.success(), "Launcher environment")?;
        for part in output.stdout.split(|byte| *byte == 0) {
            if let Some(i) = part.iter().position(|byte| *byte == b'=') {
                self.env.insert(
                    String::from_utf8(part[..i].to_vec())?,
                    String::from_utf8(part[i + 1..].to_vec())?,
                );
            }
        }
        Ok(())
    }
    pub(super) fn launch(&mut self, args: &[String], name: &str) -> Result<u32> {
        let log = File::create(self.opt.output.join(name))?;
        let mut cmd = Command::new(&args[0]);
        cmd.args(&args[1..])
            .env_clear()
            .envs(&self.env)
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log));
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        let pid = child.id();
        self.processes.push(ChildProcess(child));
        Ok(pid)
    }
    pub(super) fn call(&self, args: &[String]) -> Result<String> {
        let output = Command::new(&args[0])
            .args(&args[1..])
            .env_clear()
            .envs(&self.env)
            .output()?;
        ensure(
            output.status.success(),
            &format!(
                "Command {}: {}",
                args[0],
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().into())
    }
    pub(super) fn connection(&self, address: &str) -> Result<Connection> {
        let builder = zbus::connection::Builder::address(address)?;
        Ok(self.rt.block_on(async {
            tokio::time::timeout(Duration::from_secs(1), builder.build()).await
        })??)
    }
    pub(super) fn name_owner(&self, connection: &Connection, name: &str) -> Result<bool> {
        Ok(self.rt.block_on(async {
            let proxy = Proxy::new(
                connection,
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
            )
            .await?;
            proxy.call("NameHasOwner", &(name,)).await
        })?)
    }
}
