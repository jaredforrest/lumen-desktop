use super::*;
impl Fixture {
    pub fn start_pointer(&mut self) -> Result<()> {
        let path = self.options.pointer.display().to_string();
        let index = self.launch(&path, &["pointer", "move", "0", "0"], "pointer", true)?;
        self.pointer = Some(index);
        pause(100);
        self.call("swaymsg", &["seat", "seat0", "cursor", "set", "960", "540"])?;
        Ok(())
    }
    pub fn pointer(&mut self, value: &str) -> Result<()> {
        let index = self.pointer.ok_or("Missing pointer")?;
        let pipe = self.processes[index]
            .0
            .stdin
            .as_mut()
            .ok_or("Missing pointer pipe")?;
        pipe.write_all(value.as_bytes())?;
        pipe.flush()?;
        Ok(())
    }
    pub fn move_to(&mut self, position: &mut (i64, i64), x: i64, y: i64) -> Result<()> {
        self.pointer(&format!("m {} {}\n", x - position.0, y - position.1))?;
        *position = (x, y);
        pause(80);
        Ok(())
    }
    pub fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut all = vec![
            "-p",
            self.qml.to_str().ok_or("QML path")?,
            "ipc",
            "call",
            "fixture",
            method,
        ];
        all.extend(args);
        self.call("quickshell", &all)
    }
    pub fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("state", &[])?)?)
    }
    pub fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-t", "get_tree"])?,
        )?)
    }
    pub fn screenshot(&self, name: &str) -> Result<()> {
        self.call(
            "grim",
            &[self
                .options
                .output
                .join(name)
                .to_str()
                .ok_or("Screenshot path")?],
        )?;
        Ok(())
    }
    pub fn sibling(&self, name: &str) -> Result<PathBuf> {
        Ok(env::current_exe()?
            .parent()
            .ok_or("Binary parent")?
            .join(name))
    }
    pub fn install_stub(&mut self) -> Result<PathBuf> {
        let bin = self.options.output.join("bin");
        fs::create_dir(&bin)?;
        let service = bin.join("lumen-appearance");
        symlink(self.sibling("lumen-appearance")?, &service)?;
        self.env.insert(
            "PATH".into(),
            format!(
                "{}:{}",
                bin.display(),
                self.env.get("PATH").cloned().unwrap_or_default()
            ),
        );
        self.env.insert(
            "LUMEN_DOCK_AUDIT_OUTPUT".into(),
            self.options.output.display().to_string(),
        );
        Ok(service)
    }
}
