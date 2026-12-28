use super::*;
impl Driver {
    pub(super) fn views(&self) -> Result<()> {
        for (view_key, view) in [
            ("1", "grid"),
            ("2", "list"),
            ("3", "columns"),
            ("4", "gallery"),
        ] {
            self.key(&["-M", "ctrl", "-k", view_key, "-m", "ctrl"])?;
            self.wait_for("Studio view", || Ok(self.state()?["view"] == view))?;
            thread::sleep(Duration::from_millis(450));
            self.capture(&format!("files-{view}.png"))?;
            self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
            self.wait_for("All sample files selected", || {
                Ok(self.state()?["selection"]
                    .as_array()
                    .is_some_and(|rows| rows.len() == 14))
            })?;
            thread::sleep(Duration::from_millis(200));
            self.capture(&format!("files-{view}-selected.png"))?;
            self.file_actions(view)?;
            self.key(&["-k", "Escape"])?;
        }
        Ok(())
    }
    pub(super) fn quicklook(&self) -> Result<()> {
        self.select_picture()?;
        self.key(&["-k", "space"])?;
        self.wait_for("Image Quick Look", || {
            Ok(self.ipc_json("quickLookStatus", &[])?["type"] == "image")
        })?;
        thread::sleep(Duration::from_millis(400));
        self.capture("files-image-preview.png")?;
        self.key(&["-k", "Escape"])?;
        thread::sleep(Duration::from_millis(400));
        self.capture("desktop.png")?;
        Ok(())
    }

    fn file_actions(&self, view: &str) -> Result<()> {
        self.key(&["-M", "shift", "-k", "F10", "-m", "shift"])?;
        self.wait_for("Selected file actions", || {
            Ok(self.state()?["contextMenu"] == true)
        })?;
        thread::sleep(Duration::from_millis(250));
        self.capture(&format!("files-{view}-actions.png"))?;
        let placement = self.state()?["contextMenuRect"].clone();
        self.check_placement(&placement)?;
        save_json(
            &self
                .run
                .join(format!("files-{view}-actions-placement.json")),
            &placement,
        )?;
        self.key(&["-k", "Escape"])?;
        self.wait_for("File actions dismissed", || {
            Ok(self.state()?["contextMenu"] == false)
        })?;
        self.overflow(view, &placement)?;
        Ok(())
    }
    fn check_placement(&self, placement: &Value) -> Result<()> {
        require(
            number(&placement, "x")? >= 0.
                && number(&placement, "x")? < number(&placement, "windowWidth")?
                && number(&placement, "y")? >= 0.
                && number(&placement, "y")? < number(&placement, "windowHeight")?,
            "Keyboard context menu starts outside its owner",
        )?;
        Ok(())
    }
    fn overflow(&self, view: &str, placement: &Value) -> Result<()> {
        if view == "list" {
            if let Some(pointer) = env::var_os("LUMEN_REVIEW_POINTER_BIN") {
                let node = self.window("Files — Studio")?;
                let rect = &node["rect"];
                self.run_command(
                    "swaymsg",
                    &[&format!(
                        "seat seat0 cursor set {} {}",
                        integer(rect, "x")? + integer(rect, "width")? - 24,
                        integer(rect, "y")? + number(&placement, "y")? as i64
                    )],
                )?;
                self.run_command(
                    Path::new(&pointer).to_str().ok_or("Pointer path")?,
                    &["pointer", "click", "right"],
                )?;
                self.wait_for("Pointer context menu", || {
                    Ok(self.state()?["contextMenu"] == true)
                })?;
                thread::sleep(Duration::from_millis(250));
                self.check_overflow()?;
            }
        }
        Ok(())
    }
    fn check_overflow(&self) -> Result<()> {
        let edge = self.state()?["contextMenuRect"].clone();
        if env::var("LUMEN_RELEASE_SCALE").unwrap_or("1".into()) == "1" {
            require(
                number(&edge, "x")? + number(&edge, "width")? > number(&edge, "windowWidth")?,
                "Pointer context menu remained constrained to its owner",
            )?;
        }
        save_json(
            &self.run.join("files-context-overflow-placement.json"),
            &edge,
        )?;
        self.capture("files-context-overflow.png")?;
        self.key(&["-k", "Escape"])?;
        self.wait_for("Pointer actions dismissed", || {
            Ok(self.state()?["contextMenu"] == false)
        })?;
        Ok(())
    }
    fn select_picture(&self) -> Result<()> {
        self.key(&["-M", "ctrl", "-k", "2", "-m", "ctrl"])?;
        self.key(&[
            "-k", "Down", "-k", "Down", "-k", "Down", "-k", "Down", "-k", "Down",
        ])?;
        self.wait_for("Image selection", || {
            Ok(self.state()?["selected"] == "Landscape.png")
        })?;
        self.key(&["-M", "ctrl", "-k", "4", "-m", "ctrl"])?;
        self.wait_for("Selected image in Gallery", || {
            Ok(self.state()?["view"] == "gallery" && self.state()?["selected"] == "Landscape.png")
        })?;
        thread::sleep(Duration::from_millis(350));
        self.capture("files-gallery-image.png")?;
        Ok(())
    }
}
