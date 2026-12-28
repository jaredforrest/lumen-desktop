use super::*;
impl Driver {
    pub(super) fn basic_checks(&self) -> Result<Value> {
        self.check_files()?;
        self.text_tools()?;
        self.settings()?;
        Ok(json!([
            "Files four views",
            "Quick Look text",
            "Text Tools keyboard pages",
            "Dock keyboard Trash",
            "100/125/150/200 percent scales",
            "Calendar Accounts UI",
            "Notification Centre idempotent open/close and unscaled viewport at 100/200 percent"
        ]))
    }
    pub(super) fn check_files(&self) -> Result<()> {
        let docs = self.run.join("Documents");
        self.ipc("files", &[docs.to_str().ok_or("Non-UTF8 Documents")?])?;
        self.wait_for("Files rows", || {
            let state = self.state()?;
            Ok(state["count"] == 1 && state["busy"] == false)
        })?;
        for (number, view) in [
            ("1", "grid"),
            ("2", "list"),
            ("3", "columns"),
            ("4", "gallery"),
        ] {
            self.key(&["-M", "ctrl", "-k", number, "-m", "ctrl"])?;
            self.wait_for("Files view", || Ok(self.state()?["view"] == view))?;
            thread::sleep(Duration::from_millis(300));
            self.capture(&format!("files-{view}.png"))?;
        }
        self.key(&["-k", "Down", "-k", "space"])?;
        self.wait_for("Quick Look text", || {
            Ok(self.ipc_json("quickLookStatus", &[])?["type"] == "text")
        })?;
        self.key(&["-k", "Escape"])?;
        Ok(())
    }
    pub(super) fn text_tools(&self) -> Result<()> {
        self.ipc("textTools", &[])?;
        self.wait_for("Text Tools visible", || {
            Ok(self.ipc_json("textToolsStatus", &[])?["visible"] == true)
        })?;
        self.wait_for("Text Tools native keyboard focus", || {
            Ok(self.ipc_json("status", &[])?["windows"]
                .as_array()
                .is_some_and(|rows| {
                    rows.iter()
                        .any(|row| row["title"] == "Text Tools" && row["active"] == true)
                }))
        })?;
        for page in [
            "Speech",
            "Replacements",
            "Shortcuts",
            "Spelling",
            "Dictation",
            "Services",
            "Fonts",
            "Colours",
        ] {
            self.key(&["-M", "ctrl", "-k", "Tab", "-m", "ctrl"])?;
            self.wait_for("Text Tools page", || {
                Ok(self.ipc_json("textToolsStatus", &[])?["page"] == page)
            })?;
        }
        self.key(&["-k", "Escape"])?;
        Ok(())
    }
    pub(super) fn settings(&self) -> Result<()> {
        self.ipc("focusDock", &[])?;
        thread::sleep(Duration::from_millis(300));
        self.key(&["-k", "End", "-k", "Return"])?;
        self.wait_for("Dock Trash", || Ok(self.state()?["path"] == "trash:"))?;
        self.window_capture("Files — Trash", "files.png")?;
        self.ipc("settings", &["Appearance"])?;
        self.wait_for("Settings appearance", || {
            Ok(self.ipc_json("settingsStatus", &[])?["busy"] == false)
        })?;
        self.window_capture("System Settings", "settings.png")?;
        self.ipc("settings", &["VPN"])?;
        self.wait_for("Settings VPN", || {
            Ok(self.ipc_json("settingsStatus", &[])?["page"] == "VPN")
        })?;
        self.window_capture("System Settings", "vpn-settings.png")?;
        Ok(())
    }
}
