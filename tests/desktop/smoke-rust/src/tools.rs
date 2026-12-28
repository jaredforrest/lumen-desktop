use super::*;
impl Driver {
    pub(super) fn utilities(&self) -> Result<()> {
        for (method, title, filename) in [
            ("calendar", "Calendar", "calendar-app.png"),
            ("remoteDesktop", "Remote Desktop", "remote-app.png"),
            ("textTools", "Text Tools", "text-tools-app.png"),
        ] {
            self.ipc(method, &[])?;
            thread::sleep(Duration::from_millis(600));
            if method == "calendar" {
                self.review_window(title)?;
                self.key(&["-M", "ctrl", "-k", "3", "-m", "ctrl"])?;
                thread::sleep(Duration::from_millis(350));
            }
            self.window_capture(title, filename)?;
            if method == "textTools" {
                self.utility_pages()?;
            }
            if method == "calendar" {
                self.key(&["-M", "ctrl", "-k", "1", "-m", "ctrl"])?;
                thread::sleep(Duration::from_millis(350));
                self.window_capture("Calendar", "calendar-day.png")?;
                self.key(&["-M", "ctrl", "-k", "3", "-m", "ctrl"])?;
            }
        }
        Ok(())
    }
    pub(super) fn preferences(&self) -> Result<()> {
        for (page, filename) in [
            ("Appearance", "appearance.png"),
            ("Desktop & Dock", "desktop-settings.png"),
            ("Displays", "displays.png"),
            ("Sound", "sound.png"),
            ("Privacy & Security", "privacy.png"),
            ("Accessibility", "accessibility.png"),
            ("Wallpaper", "wallpaper.png"),
            ("Internet Accounts", "accounts.png"),
        ] {
            self.ipc("settings", &[page])?;
            self.wait_for("release settings page", || {
                Ok(self.ipc_json("settingsStatus", &[])?["page"] == page)
            })?;
            thread::sleep(Duration::from_millis(400));
            self.window_capture("System Settings", filename)?;
        }
        if env::var_os("LUMEN_RELEASE_SCALE").is_some() {
            self.review_window("Calendar")?;
        }
        Ok(())
    }

    fn utility_pages(&self) -> Result<()> {
        for page in [
            "Dictionary",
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
            self.wait_for("Review utility page", || {
                Ok(self.ipc_json("textToolsStatus", &[])?["page"] == page)
            })?;
            thread::sleep(Duration::from_millis(200));
            self.window_capture(
                "Text Tools",
                &format!("text-tools-{}.png", page.to_lowercase()),
            )?;
        }
        Ok(())
    }
}
