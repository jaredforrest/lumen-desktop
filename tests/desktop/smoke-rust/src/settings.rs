use super::*;
impl Driver {
    pub(super) fn settings_node(&self) -> Result<Value> {
        self.window("System Settings")
    }
    pub(super) fn press_control(&self, index: i64, tool: &Path) -> Result<()> {
        let node = self.settings_node()?;
        let rect = &node["rect"];
        self.run_command(
            "swaymsg",
            &[&format!(
                "seat seat0 cursor set {} {}",
                integer(rect, "x")? + 20 + 20 * index,
                integer(rect, "y")? + 24
            )],
        )?;
        self.run_command(
            tool.to_str().ok_or("Non-UTF8 click tool")?,
            &["pointer", "click", "left"],
        )?;
        Ok(())
    }
    pub(super) fn check_header_buttons(&self, tool: &Path) -> Result<()> {
        let before = self.settings_node()?["rect"].clone();
        self.maximize_settings(tool, &before)?;
        self.minimize_settings(tool, &before)?;
        self.press_control(0, tool)?;
        self.wait_for("Settings close", || {
            Ok(self.ipc_json("settingsStatus", &[])?["visible"] == false)
        })?;
        println!("PASS owned Settings header buttons and Dock activation restore placement");
        Ok(())
    }

    fn maximize_settings(&self, tool: &Path, before: &Value) -> Result<()> {
        self.press_control(2, tool)?;
        self.wait_for("Settings maximize", || {
            Ok(self.settings_node()?["rect"] != *before)
        })?;
        require(
            self.settings_node()?["fullscreen_mode"] == 1,
            "Full-screen header action did not enter full screen",
        )?;
        self.restore_settings(tool, before)?;
        Ok(())
    }
    fn minimize_settings(&self, tool: &Path, before: &Value) -> Result<()> {
        self.press_control(1, tool)?;
        self.wait_for("Settings minimize", || {
            Ok(self.settings_node()?["scratchpad_state"] != "none")
        })?;
        self.ipc("activate", &["lumen-system-settings"])?;
        self.wait_for("Settings activate", || {
            Ok(self.settings_node()?["scratchpad_state"] == "none")
        })?;
        let restored = self.settings_node()?["rect"].clone();
        require(
            restored["width"] == before["width"] && restored["height"] == before["height"],
            "Settings size changed after activate",
        )?;
        Ok(())
    }
    fn restore_settings(&self, tool: &Path, before: &Value) -> Result<()> {
        self.press_control(2, tool)?;
        self.wait_for("Settings restore", || {
            let node = self.settings_node()?;
            let rect = &node["rect"];
            Ok(node["fullscreen_mode"] == 0
                && rect["width"] == before["width"]
                && rect["height"] == before["height"]
                && (integer(rect, "x")? - integer(&before, "x")?).abs() <= 20
                && (integer(rect, "y")? - integer(&before, "y")?).abs() <= 20)
        })?;
        Ok(())
    }
}
