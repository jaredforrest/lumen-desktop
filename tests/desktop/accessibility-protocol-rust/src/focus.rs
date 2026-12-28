use super::*;
impl Fixture {
    pub(super) fn check_focus(&mut self) -> Result<()> {
        self.activate_focus()?;
        self.calendar_toggle()?;
        self.policy()?;
        self.state_changes()?;
        let unavailable = self.must("Unavailable command", false)?;
        let _ = self.disabled_action(&unavailable.reference)?;
        ensure(
            self.ipc("status")?["disabledPresses"] == 0,
            "Disabled command activated",
        )?;
        ensure(
            self.must("For one hour", false)?.role == "push button",
            "Focus duration role",
        )?;
        ensure(
            ["text", "entry"].contains(&self.must("Focus profile name", false)?.role.as_str()),
            "Profile name role",
        )?;
        self.ipc("close")?;
        Ok(())
    }
    fn activate_focus(&mut self) -> Result<()> {
        self.must("Focus, Off", false)?;
        self.tree_artifact("initial-tree.json")?;
        let focus = self.must("Focus, Off", false)?;
        ensure(
            focus.role == "check box" && !focus.checked,
            "Focus initial role/state",
        )?;
        self.focus(&focus.reference)?;
        check("Focus keyboard focus", || {
            Ok(self.must("Focus, Off", false)?.focused)
        })?;
        self.keys(&["-k", "space"])?;
        check("Space activates Focus", || {
            Ok(self.ipc("status")?["focus"] == true)
        })?;
        check("checked accessibility state", || {
            Ok(self.must("Focus, Work", false)?.checked)
        })?;
        Ok(())
    }
    fn calendar_toggle(&mut self) -> Result<()> {
        let toggle = self.must("Show Calendar", false)?;
        ensure(
            toggle.role == "check box" && !toggle.checked,
            "Settings toggle initial role/state",
        )?;
        self.focus(&toggle.reference)?;
        self.keys(&["-k", "space"])?;
        check("settings toggle checked state", || {
            Ok(self.must("Show Calendar", false)?.checked)
        })?;
        Ok(())
    }
    fn policy(&mut self) -> Result<()> {
        for (label, key) in [
            ("Allow critical notifications", "allowCritical"),
            ("Chat", "allowedApps"),
        ] {
            let item = self.must(label, false)?;
            ensure(
                item.role == "check box" && !item.checked,
                format!("{label} initial state"),
            )?;
            self.focus(&item.reference)?;
            self.keys(&["-k", "space"])?;
            check(&format!("Focus policy checkbox {label}"), || {
                Ok(self.must(label, false)?.checked)
            })?;
            let status = self.ipc("status")?;
            if key == "allowCritical" {
                ensure(status["profile"][key] == true, "critical policy")?
            } else {
                ensure(
                    status["profile"][key] == json!(["chat"]),
                    "allowed application policy",
                )?
            }
        }
        Ok(())
    }
    fn state_changes(&mut self) -> Result<()> {
        check("checked state event", || {
            Ok(self
                .state_events()?
                .iter()
                .any(|v| v["detail"] == "checked" && v["value"] == 1))
        })?;
        check("focused state event", || {
            Ok(self
                .state_events()?
                .iter()
                .any(|v| v["detail"] == "focused" && v["value"] == 1))
        })?;
        Ok(())
    }
}
