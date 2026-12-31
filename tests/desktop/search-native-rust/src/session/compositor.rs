use super::*;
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
        let mut child = Command::new("dbus-daemon")
            .arg("--nofork")
            .arg("--print-address=1")
            .arg(format!("--config-file={}", config.display()))
            .env_clear()
            .envs(&self.env)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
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
    pub fn wait_sway(&mut self, expected_outputs: usize) -> Result<()> {
        let socket = wait("Sway socket", 15, || {
            Ok(fs::read_dir(self.root.path())?
                .filter_map(|v| v.ok().map(|e| e.path()))
                .find(|p| {
                    p.file_name().is_some_and(|v| {
                        v.to_string_lossy().starts_with("sway-ipc")
                            && v.to_string_lossy().ends_with(".sock")
                    })
                }))
        })?;
        self.set("SWAYSOCK", s(&socket));
        wait("Sway output count", 15, || {
            Ok((self.outputs()?.len() == expected_outputs).then_some(()))
        })?;
        let wayland = wait("Wayland socket", 15, || {
            Ok(fs::read_dir(self.root.path())?
                .filter_map(|v| v.ok().map(|e| e.path()))
                .find(|p| {
                    p.file_name().is_some_and(|v| {
                        let n = v.to_string_lossy();
                        n.starts_with("wayland-") && !n.ends_with(".lock")
                    })
                }))
        })?;
        self.set(
            "WAYLAND_DISPLAY",
            wayland.file_name().unwrap().to_string_lossy().into_owned(),
        );
        Ok(())
    }
    pub fn tree(&self) -> Result<Value> {
        self.swaymsg(&["-t", "get_tree", "-r"])
    }
    pub fn outputs(&self) -> Result<Vec<Value>> {
        Ok(self
            .swaymsg(&["-t", "get_outputs", "-r"])?
            .as_array()
            .ok_or("Output list missing")?
            .iter()
            .filter(|v| v["active"] == true)
            .cloned()
            .collect())
    }
    pub fn window(&self, title: &str) -> Result<Option<Value>> {
        fn walk(node: &Value, title: &str) -> Option<Value> {
            if node["name"] == title && node["app_id"].as_str().is_some() {
                return Some(node.clone());
            }
            for key in ["nodes", "floating_nodes"] {
                if let Some(children) = node[key].as_array() {
                    for child in children {
                        if let Some(found) = walk(child, title) {
                            return Some(found);
                        }
                    }
                }
            }
            None
        }
        Ok(walk(&self.tree()?, title))
    }
    pub fn capture(&self, path: &Path, args: &[&str]) -> Result<()> {
        let mut values = args.to_vec();
        let target = s(path);
        values.push(&target);
        self.call("grim", &values)?;
        Ok(())
    }
}
