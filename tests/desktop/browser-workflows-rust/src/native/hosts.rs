use super::*;
impl AccessibilityHost for Native {
    fn launch(
        &mut self,
        command: &[String],
        log: &str,
        _environment: &BTreeMap<String, String>,
    ) -> Result<u32> {
        Native::launch(self, command, log)
    }
    fn wait_name(&mut self, address: &str, name: &str, _owner_pid: u32) -> Result<()> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let builder = zbus::connection::Builder::address(address)?;
        let connection = runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(1), builder.build()).await
        })??;
        wait(name, Duration::from_secs(15), || {
            let connection = &connection;
            let owned = name.to_string();
            let result = runtime.block_on(async {
                tokio::time::timeout(Duration::from_millis(500), async move {
                    let proxy = zbus::Proxy::new(
                        connection,
                        "org.freedesktop.DBus",
                        "/org/freedesktop/DBus",
                        "org.freedesktop.DBus",
                    )
                    .await?;
                    proxy
                        .call::<_, _, bool>("NameHasOwner", &(owned.as_str(),))
                        .await
                })
                .await
            });
            Ok(result
                .ok()
                .and_then(std::result::Result::ok)
                .filter(|v| *v)
                .map(|_| ()))
        })
    }
}
impl PortalHost for Native {
    fn launch(
        &mut self,
        command: &[String],
        log: &str,
        environment: &BTreeMap<String, String>,
    ) -> Result<u32> {
        let file = File::create(self.out.join(log))?;
        let mut proc = Command::new(&command[0]);
        proc.args(&command[1..])
            .env_clear()
            .envs(environment)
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
    fn wait_socket(&mut self, path: &Path, _owner_pid: u32) -> Result<()> {
        wait("owned chooser bus", Duration::from_secs(15), || {
            Ok(path.exists().then_some(()))
        })
    }
    fn wait_name(&mut self, address: &str, name: &str, pid: u32) -> Result<()> {
        <Native as AccessibilityHost>::wait_name(self, address, name, pid)
    }
}
