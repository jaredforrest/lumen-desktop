use super::*;
impl Driver {
    pub(super) fn review_window(&self, title: &str) -> Result<()> {
        if !self.run.join("review-qhd.json").is_file() {
            return Ok(());
        }
        let Ok(scale) = env::var("LUMEN_RELEASE_SCALE") else {
            return Ok(());
        };
        let scale: f64 = scale.parse()?;
        let node = self.window(title)?;
        let desired: (f64, f64) = match title {
            "Calendar" => (1500.0, 980.0),
            "System Settings" => (1100.0, 950.0),
            "Files — Studio" => (1400.0, 900.0),
            _ => (1000.0, 740.0),
        };
        let width = desired.0.min(2560.0 / scale - 100.0) as i64;
        let height = desired.1.min(1440.0 / scale - 180.0) as i64;
        for _ in 0..20 {
            let tree = self.tree()?;
            let other = find_node(&tree, &|n| {
                n["app_id"] == "org.quickshell" && n["id"] != node["id"] && n["visible"] == true
            });
            let Some(other) = other else {
                break;
            };
            self.run_command(
                "swaymsg",
                &[&format!("[con_id={}] move scratchpad", other["id"])],
            )?;
        }
        self.run_command("swaymsg",&[&format!("[con_id={}] move container to workspace number 1, floating enable, \
            resize set width {width} px height {height} px, move position center, focus",node["id"])])?;
        thread::sleep(Duration::from_millis(350));
        self.focus_review(title)
    }
    fn focus_review(&self, title: &str) -> Result<()> {
        if let Some(pointer) = env::var_os("LUMEN_REVIEW_POINTER_BIN") {
            let pointer = PathBuf::from(pointer);
            require(
                pointer.starts_with("/nix/store") && pointer.is_file(),
                "Immutable pointer required",
            )?;
            let rect = self.window(title)?["rect"].clone();
            self.run_command(
                "swaymsg",
                &[&format!(
                    "seat seat0 cursor set {} {}",
                    integer(&rect, "x")? + 180,
                    integer(&rect, "y")? + 18
                )],
            )?;
            self.run_command(
                pointer.to_str().ok_or("Pointer path")?,
                &["pointer", "click", "left"],
            )?;
            thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }
}
