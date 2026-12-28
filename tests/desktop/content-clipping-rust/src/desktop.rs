use super::*;
impl Fixture {
    pub(super) fn ipc(&self, command: &str) -> Result<()> {
        let answer: Value = serde_json::from_str(&self.call("swaymsg", &[command])?)?;
        require(
            answer
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["success"] == true)),
            format!("Sway IPC failed: {answer}"),
        )
    }
    pub(super) fn shell(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut argv = vec![
            "-p",
            self.qml.to_str().ok_or("QML path")?,
            "ipc",
            "call",
            "clipping",
            method,
        ];
        argv.extend(args);
        self.call("quickshell", &argv)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.shell("state", &[])?)?)
    }
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-t", "get_tree", "-r"])?,
        )?)
    }
    pub(super) fn window(&self, title: &str) -> Result<Option<Value>> {
        let tree = self.tree()?;
        let mut nodes = Vec::new();
        all_nodes(&tree, &mut nodes);
        Ok(nodes
            .into_iter()
            .find(|n| n["name"] == title && n["app_id"].as_str().is_some_and(|s| !s.is_empty()))
            .cloned())
    }
    pub(super) fn matching(&self, title: &str) -> Result<Vec<Value>> {
        let tree = self.tree()?;
        let mut nodes = Vec::new();
        all_nodes(&tree, &mut nodes);
        Ok(nodes
            .into_iter()
            .filter(|n| n["app_id"] == "org.quickshell" && n["name"] == title)
            .cloned()
            .collect())
    }
    pub(super) fn outputs(&self) -> Result<Value> {
        let value: Value =
            serde_json::from_str(&self.call("swaymsg", &["-t", "get_outputs", "-r"])?)?;
        Ok(value)
    }
    pub(super) fn output(&self, name: &str) -> Result<Value> {
        self.outputs()?
            .as_array()
            .ok_or("Output list")?
            .iter()
            .find(|row| row["name"] == name && row["active"] == true)
            .cloned()
            .ok_or_else(|| fail(format!("Missing output {name}")))
    }
    pub(super) fn pointer_command(&mut self, text: &str) -> Result<()> {
        let index = self.pointer.ok_or("Missing pointer")?;
        let stdin = self.processes[index]
            .child
            .stdin
            .as_mut()
            .ok_or("Pointer stdin")?;
        write!(stdin, "{text}")?;
        stdin.flush()?;
        Ok(())
    }
    pub(super) fn click(&mut self, x: f64, y: f64) -> Result<()> {
        self.ipc(&format!(
            "seat seat0 cursor set {} {}",
            x.round() as i64,
            y.round() as i64
        ))?;
        self.pointer_command("m 0 0\np\nr\n")
    }
    pub(super) fn start(&mut self) -> Result<()> {
        self.start_bus()?;
        let sway = self.options.sway.display().to_string();
        let config = self.options.output.join("sway.conf");
        self.launch(
            &sway,
            &[
                "-d",
                "--unsupported-gpu",
                "-c",
                config.to_str().ok_or("Config path")?,
            ],
            "compositor.log",
            false,
        )?;
        self.displays()?;
        self.ipc("lumen_window margins disable")?;
        let qml = self.qml.display().to_string();
        self.launch("quickshell", &["-p", &qml], "shell.log", false)?;
        wait("clipping ready", || {
            Ok((self.shell("ready", &[])? == "true").then_some(()))
        })?;
        wait("graphics API", || {
            Ok((self.state()?["graphicsApi"]
                .as_i64()
                .is_some_and(|v| v != 0))
            .then_some(()))
        })?;
        self.start_input()?;
        Ok(())
    }

    fn displays(&mut self) -> Result<()> {
        let socket = wait("Sway socket", || {
            Ok(fs::read_dir(&self.runtime)?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .find(|p| {
                    p.file_name().is_some_and(|n| {
                        n.to_string_lossy().starts_with("sway-ipc.")
                            && n.to_string_lossy().ends_with(".sock")
                    })
                }))
        })?;
        self.env
            .insert("SWAYSOCK".into(), socket.display().to_string());
        wait("two outputs", || {
            Ok((self
                .outputs()?
                .as_array()
                .is_some_and(|rows| rows.iter().filter(|r| r["active"] == true).count() == 2))
            .then_some(()))
        })?;
        self.ipc("focus output HEADLESS-1")?;
        let display = wait("Wayland display", || {
            Ok(fs::read_dir(&self.runtime)?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .find(|p| {
                    p.file_name().is_some_and(|n| {
                        n.to_string_lossy().starts_with("wayland-")
                            && !n.to_string_lossy().ends_with(".lock")
                    })
                }))
        })?;
        self.env.insert(
            "WAYLAND_DISPLAY".into(),
            display
                .file_name()
                .ok_or("Display filename")?
                .to_string_lossy()
                .into_owned(),
        );
        Ok(())
    }
}
impl Fixture {
    fn start_input(&mut self) -> Result<()> {
        let pointer = self.options.pointer.display().to_string();
        self.pointer = Some(self.launch(
            &pointer,
            &["pointer", "move", "0", "0"],
            "pointer.log",
            true,
        )?);
        self.pointer_command("m 0 0\n")?;
        self.launch("wtype", &["-s", "60000"], "keyboard.log", false)?;
        let native = self.options.native_frame;
        wait("settings window", || {
            Ok(self
                .window("System Settings")?
                .filter(|w| !native || w["deco_rect"]["height"].as_i64().is_some_and(|h| h > 0)))
        })?;
        Ok(())
    }
}
