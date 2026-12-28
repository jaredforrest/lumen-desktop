use super::*;

impl Test {
    pub(super) fn record_save(&self) -> Result<()> {
        fs::write(
            self.f.out.join("after-save-state.json"),
            serde_json::to_vec_pretty(&self.state()?)?,
        )?;
        fs::write(
            self.f.out.join("after-save-tree.json"),
            serde_json::to_vec_pretty(&self.f.tree()?)?,
        )?;
        self.f
            .capture(&self.f.out.join("after-save.png"), &["-o", "HEADLESS-1"])?;
        Ok(())
    }
}

impl Test {
    pub(super) fn save_chooser(&mut self, path: &Path) -> Result<Value> {
        ensure(
            path.parent() == self.source.parent(),
            "Save target outside private source folder",
        )?;
        let chooser = self.chooser()?;
        ensure(chooser["focused"] == true, "Chooser did not focus")?;
        // Click the visible native filename field before sending acknowledged evdev keys.
        // These positions are relative to the fixed 600x505 Qt native chooser in this
        // private 1200x900 display. The window identity is verified above.
        ensure(
            chooser["window_rect"]["width"].as_i64() == Some(598)
                && chooser["window_rect"]["height"].as_i64() == Some(472),
            "Native chooser geometry changed",
        )?;
        Ok(chooser)
    }
}

impl Test {
    pub(super) fn chooser(&mut self) -> Result<Value> {
        self.click("Save Copy…")?;
        let n = wait("native Save Annotated Copy chooser", 12, || {
            Ok(node(&self.f.tree()?, self.shell, "Save Annotated Copy"))
        })?;
        self.f.ipc(&format!(
            "[con_id={}] focus",
            n["id"].as_i64().ok_or("chooser id")?
        ))?;
        Ok(n)
    }
    pub(super) fn chooser_point(&mut self, n: &Value, x: f64, y: f64) -> Result<()> {
        let x = round(
            n["rect"]["x"].as_f64().ok_or("chooser x")?
                + n["window_rect"]["x"].as_f64().unwrap_or(0.)
                + x,
        );
        let y = round(
            n["rect"]["y"].as_f64().ok_or("chooser y")?
                + n["window_rect"]["y"].as_f64().unwrap_or(0.)
                + y,
        );
        self.f.ipc(&format!("seat seat0 cursor set {x} {y}"))?;
        self.f.write(self.pointer, "m 0.5 0.5\n")?;
        Ok(())
    }
    pub(super) fn save_path(&mut self, path: &Path, hold: bool) -> Result<()> {
        let chooser = self.save_chooser(path)?;

        self.chooser_point(&chooser, 242., 416.)?;
        self.f.write(self.pointer, "p\nr\n")?;
        self.keyboard
            .key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.keyboard.type_text(
            path.file_name()
                .ok_or("filename")?
                .to_str()
                .ok_or("filename UTF-8")?,
        )?;
        self.chooser_point(&chooser, 446., 449.)?;
        self.f.write(self.pointer, "p\n")?;
        pause(80);
        if !hold {
            self.f.write(self.pointer, "r\n")?;
        }
        self.record_save()?;

        Ok(())
    }
    pub(super) fn check(&mut self, name: &'static str) {
        self.checks.push(name)
    }
}
