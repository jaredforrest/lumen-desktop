use super::*;
impl Driver {
    pub(super) fn execute(mut self) -> Result<()> {
        if env::var_os("LUMEN_RELEASE_CAPTURE").is_some() {
            self.review_providers()?;
        }
        let capabilities = self.compositor()?;
        if self.opt.window_visuals {
            return self.review_visuals();
        }
        self.start_notifications()?;
        if self.opt.menu_only {
            return self.menu_only();
        }
        if self.opt.desktop_widgets {
            self.widgets()?;
        }
        let checks = self.basic_checks()?;
        if capabilities["native_window_actions"] == true {
            if let Some(tool) = &self.opt.click_pointer {
                self.check_header_buttons(tool)?;
            }
        }
        let checks = checks
            .as_array()
            .ok_or("Basic checks are not array")?
            .iter()
            .map(|value| value.as_str().unwrap_or("").into())
            .collect();
        if env::var_os("LUMEN_RELEASE_CAPTURE").is_some() {
            self.release_capture(checks)
        } else {
            self.finish(checks)
        }
    }

    fn review_visuals(&mut self) -> Result<()> {
        require(
            env::var_os("LUMEN_REVIEW_CODEX_BIN").is_some(),
            "Window visuals require an explicit immutable application binary",
        )?;
        let scale = env::var("LUMEN_RELEASE_SCALE").unwrap_or("1".into());
        require(
            ["1", "1.25", "1.5"].contains(&scale.as_str()),
            "Unsupported visual scale",
        )?;
        self.run_command(
            "swaymsg",
            &[&format!(
                "output HEADLESS-1 resolution 2560x1440 scale {scale}"
            )],
        )?;
        save_json(
            &self.run.join("review-qhd.json"),
            &json!({"width":2560,"height":1440,"scale":scale}),
        )?;
        return self.review_application_capture("codex", "LUMEN_REVIEW_CODEX_BIN");
    }
    fn start_notifications(&mut self) -> Result<()> {
        if env::var_os("LUMEN_RELEASE_CAPTURE").is_some() {
            let notification = PathBuf::from(
                self.vars
                    .get("LUMEN_NOTIFICATION_HELPER")
                    .ok_or("Pinned notification service missing")?,
            );
            self.launch(&notification, &["serve"], "review-notifications")?;
        }
        Ok(())
    }
}
