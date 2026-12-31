use super::*;
impl Fixture {
    pub(super) fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut c = Command::new(program);
        c.args(args).env_clear().envs(&self.env);
        c
    }
    pub(super) fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        let output = self.command(program, args).output()?;
        require(
            output.status.success(),
            format!(
                "{program} {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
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
        let mut c = self.command(program, args);
        c.stdout(file.try_clone()?).stderr(file);
        if pipe {
            c.stdin(Stdio::piped());
        }
        unsafe {
            c.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        let argv = std::iter::once(program.to_owned())
            .chain(args.iter().map(|s| s.to_string()))
            .collect();
        self.processes.push(Managed {
            child: c.spawn()?,
            argv,
        });
        Ok(self.processes.len() - 1)
    }
    pub(super) fn start_bus(&mut self) -> Result<()> {
        self.env.insert(
            "DBUS_SYSTEM_BUS_ADDRESS".into(),
            format!("unix:path={}", self.runtime.join("no-system-bus").display()),
        );
        let config = self.options.output.join("bus.conf");
        fs::write(
            &config,
            format!(
                "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                    own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
                self.runtime.display()
            ),
        )?;
        let log = File::create(self.options.output.join("bus.log"))?;
        let mut command = self.command(
            "dbus-daemon",
            &[
                "--nofork",
                "--print-address=1",
                &format!("--config-file={}", config.display()),
            ],
        );
        command.stdout(Stdio::piped()).stderr(log);
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        let mut child = command.spawn()?;
        let mut address = String::new();
        BufReader::new(child.stdout.as_mut().ok_or("Bus stdout")?).read_line(&mut address)?;
        require(
            address.starts_with("unix:"),
            "Private bus did not publish an address",
        )?;
        self.processes.push(Managed {
            child,
            argv: vec![
                "dbus-daemon".into(),
                "--nofork".into(),
                "--print-address=1".into(),
                format!("--config-file={}", config.display()),
            ],
        });
        self.env.insert(
            "DBUS_SESSION_BUS_ADDRESS".into(),
            address.trim().to_string(),
        );
        Ok(())
    }
}
