use super::*;
impl Driver {
    pub(super) fn accessibility(&self) -> Result<()> {
        self.ipc("settings", &["Accessibility"])?;
        let mut preference_checks = Vec::new();
        for (key, label, control_id) in [
            (
                "reduceTransparency",
                "Reduce transparency",
                "reduce-transparency",
            ),
            ("reduceMotion", "Reduce motion", "reduce-motion"),
            ("increaseContrast", "Increase contrast", "increase-contrast"),
        ] {
            self.focus_preference(label, control_id)?;
            self.toggle_preference(key, &mut preference_checks)?;
        }
        save_json(
            &self.run.join("accessibility-preference-checks.json"),
            &json!({"scope":"Physical keyboard through Settings search, actual switch activation, private persistence \
                and published appearance state", "checks":preference_checks}),
        )?;
        Ok(())
    }
    pub(super) fn scales(&self) -> Result<()> {
        self.ipc("settings", &["Displays"])?;
        for scale in if env::var_os("LUMEN_RELEASE_SCALE").is_some() {
            vec![]
        } else {
            vec!["1.25", "1.5"]
        } {
            self.run_command("swaymsg", &[&format!("output HEADLESS-1 scale {scale}")])?;
            let expected = (1440.0 / scale.parse::<f64>()?).round() as i64;
            self.wait_for("Output scale observed by the shell", || {
                Ok(self.ipc_json("status", &[])?["screens"]
                    .as_array()
                    .is_some_and(|rows| {
                        rows.iter().any(|row| {
                            row["name"] == "HEADLESS-1" && row["width"].as_i64() == Some(expected)
                        })
                    }))
            })?;
            thread::sleep(Duration::from_millis(600));
            self.capture(&format!("displays-scale-{scale}.png"))?;
        }
        if env::var_os("LUMEN_RELEASE_SCALE").is_none() {
            self.run_command("swaymsg", &["output HEADLESS-1 scale 1"])?;
        }
        Ok(())
    }

    fn focus_preference(&self, label: &str, control_id: &str) -> Result<()> {
        self.ipc("settings", &["Accessibility"])?;
        self.review_window("System Settings")?;
        self.key(&["-M", "ctrl", "-k", "f", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&[label])?;
        self.key(&["-k", "Return"])?;
        self.wait_for("Accessible setting receives keyboard focus", || {
            let state = self.ipc_json("settingsStatus", &[])?;
            Ok(state["controlId"] == control_id
                && state["controlFocused"] == true
                && state["busy"] == false)
        })?;
        Ok(())
    }
    fn toggle_preference(&self, key: &str, preference_checks: &mut Vec<Value>) -> Result<()> {
        for enabled in [true, false] {
            self.key(&["-k", "space"])?;
            self.wait_for("Saved accessibility preference", || {
                Ok(
                    read_json(&self.run.join("review-settings.json"))?["appearance"][key]
                        == enabled
                        && read_json(Path::new(
                            self.vars
                                .get("LUMEN_APPEARANCE_STATE")
                                .ok_or("Appearance path")?,
                        ))?["preferences"][key]
                            == enabled
                        && self.ipc_json("settingsStatus", &[])?["busy"] == false,
                )
            })?;
            preference_checks.push(
                json!({"key":key,"enabled":enabled,"persisted":true,"appearancePublished":true}),
            );
            if enabled {
                thread::sleep(Duration::from_millis(250));
                self.capture(&format!("accessibility-{key}.png"))?;
            }
        }
        Ok(())
    }
}
