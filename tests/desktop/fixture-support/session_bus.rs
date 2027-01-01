impl Session {
    pub fn start_bus(&mut self) -> Result<()> {
        let runtime = self.root.path().to_owned();
        self.set(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}", runtime.join("no-system-bus").display()),
        );
        let config = self.out.join("bus.conf");
        fs::write(
            &config,
            format!(
                "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                    own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
                runtime.display()
            ),
        )?;
        let log = File::create(self.out.join("bus.log"))?;
        let mut child = private_bus::daemon("dbus-daemon", &config, &self.env)
            .stdin(Stdio::null())
            .stderr(Stdio::from(log))
            .process_group(0)
            .spawn()?;
        let mut address = String::new();
        BufReader::new(child.stdout.take().ok_or("Private bus stdout missing")?)
            .read_line(&mut address)?;
        ensure(
            address.starts_with("unix:"),
            format!("Private bus did not publish address: {address}"),
        )?;
        self.set("DBUS_SESSION_BUS_ADDRESS", address.trim().to_owned());
        self.children.push(Managed {
            child,
            argv: vec!["dbus-daemon".into(), "--nofork".into()],
        });
        Ok(())
    }
}
