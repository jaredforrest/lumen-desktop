use super::*;
impl Driver {
    pub(super) fn drag_checks(&self, tool: &Path, checks: &mut Vec<String>) -> Result<()> {
        self.run_command("swaymsg", &["output HEADLESS-1 scale 1"])?;
        thread::sleep(Duration::from_millis(400));
        for (number, view, start, delta) in [
            ("1", "grid", (366, 150), (-112, 0)),
            ("2", "list", (300, 177), (0, -31)),
        ] {
            let (folder, payload) = self.open_drag(number, view)?;
            self.drag(tool, start, delta)?;
            self.wait_for("spring open drop", || {
                Ok(folder.join("Target/payload.txt").exists() && self.state()?["working"] == false)
            })?;
            require(
                self.state()?["path"] == folder.join("Target").display().to_string(),
                "Spring target path incorrect",
            )?;
            require(
                fs::read(&payload)? == fs::read(folder.join("Target/payload.txt"))?,
                "Spring drop changed payload",
            )?;
            checks.push(format!(
                "{view} spring-open/drop without further pointer movement; source retained"
            ));
        }
        Ok(())
    }

    pub(super) fn open_drag(&self, number: &str, view: &str) -> Result<(PathBuf, PathBuf)> {
        let folder = self.run.join(format!("drag-{view}"));
        fs::create_dir(&folder)?;
        fs::create_dir(folder.join("Target"))?;
        let payload = folder.join("payload.txt");
        write(&payload, "stationary spring-drop fixture")?;
        self.ipc("files", &[folder.to_str().ok_or("Non-UTF8 drag folder")?])?;
        self.wait_for("drag fixture folder", || {
            let state = self.state()?;
            Ok(state["path"] == folder.display().to_string()
                && state["count"] == 2
                && state["busy"] == false)
        })?;
        self.key(&["-M", "ctrl", "-k", number, "-m", "ctrl"])?;
        self.wait_for("drag fixture view", || Ok(self.state()?["view"] == view))?;
        thread::sleep(Duration::from_millis(400));
        Ok((folder, payload))
    }
    fn drag(&self, tool: &Path, start: (i64, i64), delta: (i32, i32)) -> Result<()> {
        let tree = self.tree()?;
        let window = find_node(&tree, &|node| {
            node["focused"] == true && node["app_id"] == "org.quickshell"
        })
        .ok_or("Focused Quickshell drag window unavailable")?;
        let rect = &window["rect"];
        self.run_command(
            "swaymsg",
            &[&format!(
                "seat seat0 cursor set {} {}",
                integer(rect, "x")? + start.0,
                integer(rect, "y")? + start.1
            )],
        )?;
        self.run_command(
            tool.to_str().ok_or("Non-UTF8 drag pointer tool")?,
            &[
                "pointer",
                "move",
                &delta.0.to_string(),
                &delta.1.to_string(),
            ],
        )?;
        Ok(())
    }
}
