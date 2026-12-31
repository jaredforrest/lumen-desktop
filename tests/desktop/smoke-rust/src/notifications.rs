use super::*;
impl Driver {
    pub(super) fn calendar(&self) -> Result<()> {
        self.ipc("notificationCentre", &["open"])?;
        thread::sleep(Duration::from_millis(500));
        self.capture("calendar-panel.png")?;
        self.wait_for("Notification transport", || {
            Ok(self.ipc_json("notificationStatus", &[])?["available"] == true)
        })?;
        self.review_notify(
            "Calendar",
            "Design review in 10 minutes",
            "Studio - bring the latest layout sketches.",
        )?;
        self.wait_for("One notification", || {
            Ok(self.ipc_json("notificationStatus", &[])?["count"] == 1)
        })?;
        thread::sleep(Duration::from_millis(300));
        self.capture("notifications-single.png")?;
        if env::var_os("LUMEN_REVIEW_CORNER_DIAGNOSTICS").is_some() {
            self.run_command(
                "swaymsg",
                &["layer_effects \"lumen-menu-popup\" \"blur disable\""],
            )?;
            thread::sleep(Duration::from_millis(250));
            self.capture("notification-no-blur.png")?;
            self.run_command("swaymsg",
                &["layer_effects \"lumen-menu-popup\" \"blur enable; blur_ignore_transparent enable\""])?;
            thread::sleep(Duration::from_millis(250));
        }
        Ok(())
    }
    pub(super) fn stack(&self) -> Result<()> {
        self.review_notify("Calendar", "Lunch with Sam", "Today at 12:30.")?;
        self.review_notify("Calendar", "Release planning", "Today at 14:00.")?;
        self.wait_for("Calendar stack", || {
            Ok(self.ipc_json("notificationStatus", &[])?["count"] == 3)
        })?;
        thread::sleep(Duration::from_millis(300));
        self.capture("notifications-stack.png")?;
        Ok(())
    }
    pub(super) fn expand(&self) -> Result<()> {
        if let Some(pointer) = env::var_os("LUMEN_REVIEW_POINTER_BIN") {
            let pointer = PathBuf::from(pointer);
            require(
                pointer.starts_with("/nix/store") && pointer.is_file(),
                "Immutable pointer fixture required",
            )?;
            let stack =
                self.ipc_json("layout", &[])?[0]["calendar"]["notificationGroups"][0].clone();
            self.run_command(
                "swaymsg",
                &[&format!(
                    "seat seat0 cursor set {} {}",
                    number(&stack, "x")? + number(&stack, "width")? / 2.,
                    number(&stack, "y")? + number(&stack, "height")? / 2.
                )],
            )?;
            self.run_command(
                pointer.to_str().ok_or("Pointer path")?,
                &["pointer", "click", "left"],
            )?;
            self.wait_for("Notification stack expanded",
                ||Ok(self.ipc_json("layout",&[])?[0]["calendar"]["notificationGroups"][0]["expanded"]==true))?;
            thread::sleep(Duration::from_millis(250));
            self.capture("notifications-expanded.png")?;
            self.collapse(&pointer)?;
        }
        Ok(())
    }
    pub(super) fn groups(&self) -> Result<()> {
        self.review_notify(
            "Files",
            "Copy complete",
            "Project assets are ready in Studio.",
        )?;
        self.review_notify("Files", "Export complete", "The preview has been saved.")?;
        self.wait_for("Multiple notification groups", || {
            Ok(self.ipc_json("notificationStatus", &[])?["count"] == 5)
        })?;
        thread::sleep(Duration::from_millis(300));
        self.capture("notifications-groups.png")?;
        self.ipc("notificationCentre", &["close"])?;
        Ok(())
    }

    fn collapse(&self, pointer: &Path) -> Result<()> {
        let stack = self.ipc_json("layout", &[])?[0]["calendar"]["notificationGroups"][0].clone();
        self.run_command(
            "swaymsg",
            &[&format!(
                "seat seat0 cursor set {} {}",
                number(&stack, "x")? + 50.,
                number(&stack, "y")? + 13.
            )],
        )?;
        self.run_command(
            pointer.to_str().ok_or("Pointer path")?,
            &["pointer", "click", "left"],
        )?;
        self.wait_for("Notification stack collapsed", || {
            Ok(
                self.ipc_json("layout", &[])?[0]["calendar"]["notificationGroups"][0]["expanded"]
                    == false,
            )
        })?;
        Ok(())
    }
    pub(super) fn review_notify(&self, app: &str, title: &str, body: &str) -> Result<()> {
        self.run_command(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.freedesktop.Notifications",
                "--object-path",
                "/org/freedesktop/Notifications",
                "--method",
                "org.freedesktop.Notifications.Notify",
                app,
                "0",
                "",
                title,
                body,
                "[]",
                "{}",
                "0",
            ],
        )?;
        Ok(())
    }
}
