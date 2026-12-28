use super::*;
impl Fixture {
    pub(super) fn run_dock(&mut self) -> Result<()> {
        self.open_dock()?;
        self.capture_window()?;
        self.close_window()?;
        self.bystander()?;
        self.disabled_quit()?;
        self.focus_window()?;
        self.activate_app()?;
        self.keyboard_app()?;
        for v in self.native_windows()?.values() {
            if let Some(id) = v["id"].as_i64() {
                self.cmd(&["swaymsg", &format!("[con_id={id}]"), "kill"])?;
            }
        }
        Ok(())
    }

    fn open_dock(&mut self) -> Result<()> {
        for (app, title) in [
            ("source", "Dock Source"),
            ("other", "Dock Other"),
            ("bystander", "Dock Bystander"),
        ] {
            self.start(
                &[
                    "foot",
                    &format!("--app-id=accessibility-dock-{app}"),
                    &format!("--title={title}"),
                    "sleep",
                    "180",
                ],
                &format!("dock-{app}.log"),
            )?;
        }
        check("three disposable Dock windows", || {
            Ok(self.native_windows()?.len() == 3)
        })?;
        check("Dock native foreign-toplevel handles", || {
            Ok(self.ipc("dockStatus")?["windows"]
                .as_array()
                .is_some_and(|a| a.len() == 2))
        })?;
        self.ipc("dockOpen")?;
        check("Dock menu window", || {
            Ok(self.ipc("dockStatus")?["open"] == true)
        })?;
        Ok(())
    }
    fn capture_window(&mut self) -> Result<()> {
        thread::sleep(Duration::from_millis(300));
        let row = self.named("Open New", false)?;
        save(
            &self.output("dock-row-protocol.json"),
            &row.as_ref().map(Row::json).unwrap_or(Value::Null),
        )?;
        self.keys(&["-k", "Down", "-k", "Down"])?;
        check("keyboard captures first native menu window", || {
            Ok(self.ipc("dockStatus")?["index"] == 1)
        })?;
        Ok(())
    }
    fn close_window(&mut self) -> Result<()> {
        let captured = self.ipc("dockStatus")?["windows"][0]
            .as_str()
            .ok_or("captured Dock window")?
            .to_string();
        let con = self
            .native_windows()?
            .get(&captured)
            .ok_or("captured native window")?["id"]
            .as_i64()
            .ok_or("captured con id")?;
        self.cmd(&["swaymsg", &format!("[con_id={con}]"), "kill"])?;
        check("selected native window closes", || {
            Ok(self.ipc("dockStatus")?["windows"]
                .as_array()
                .is_some_and(|a| a.len() == 1))
        })?;
        Ok(())
    }
    fn bystander(&mut self) -> Result<()> {
        let bystander = self
            .native_windows()?
            .get("Dock Bystander")
            .ok_or("Dock bystander")?["id"]
            .as_i64()
            .ok_or("bystander id")?;
        self.cmd(&["swaymsg", &format!("[con_id={bystander}]"), "focus"])?;
        self.keys(&["-k", "Return"])?;
        check("stale Dock confirmation resolves", || {
            Ok(self.ipc("dockStatus")?["open"] == false)
        })?;
        ensure(
            self.ipc("dockStatus")?["focuses"] == json!([]),
            "Stale Dock window focus",
        )?;
        ensure(
            self.native_windows()?
                .get("Dock Bystander")
                .ok_or("bystander")?["focused"]
                == true,
            "Bystander lost focus",
        )?;
        Ok(())
    }
    fn disabled_quit(&mut self) -> Result<()> {
        self.ipc("dockOpen")?;
        let open_new = self.must("Open New", true)?;
        ensure(
            open_new.role == "menu item" && open_new.enabled,
            "Dock open-new role/state",
        )?;
        let unavailable = self.must("Request Quit", true)?;
        ensure(
            !unavailable.enabled && !unavailable.sensitive,
            "Dock unavailable action enabled",
        )?;
        let _ = self.disabled_action(&unavailable.reference)?;
        ensure(
            self.ipc("dockStatus")?["quits"] == json!([]),
            "Unavailable Dock quit executed",
        )?;
        Ok(())
    }
    fn focus_window(&mut self) -> Result<()> {
        let remaining = self.ipc("dockStatus")?["windows"][0]
            .as_str()
            .ok_or("remaining Dock window")?
            .to_string();
        let target = self.must(&remaining, true)?;
        ensure(target.role == "menu item", "Native Dock item role")?;
        ensure(self.action(&target.reference)?, "Native Dock window AT-SPI")?;
        check("assistive Dock window action once", || {
            Ok(self.ipc("dockStatus")?["focuses"] == json!([remaining]))
        })?;
        check("actual native captured Dock window focus", || {
            Ok(self
                .native_windows()?
                .get(&remaining)
                .is_some_and(|v| v["focused"] == true))
        })?;
        self.stale_action(&target.reference)?;
        thread::sleep(Duration::from_millis(200));
        ensure(
            self.ipc("dockStatus")?["focuses"] == json!([remaining]),
            "Stale Dock window action replay",
        )?;
        Ok(())
    }
    fn activate_app(&mut self) -> Result<()> {
        self.ipc("dockOpen")?;
        let open_new = self.must("Open New", true)?;
        ensure(self.action(&open_new.reference)?, "Current Dock app action")?;
        check("assistive Dock app action once", || {
            Ok(self.ipc("dockStatus")?["activations"] == json!(["fixture-dock"]))
        })?;
        self.ipc("dockOpen")?;
        check("fresh Dock menu", || {
            Ok(self.ipc("dockStatus")?["open"] == true)
        })?;
        self.stale_action(&open_new.reference)?;
        thread::sleep(Duration::from_millis(200));
        ensure(
            self.ipc("dockStatus")?["activations"] == json!(["fixture-dock"]),
            "Old Dock action replayed",
        )?;
        Ok(())
    }
    fn keyboard_app(&mut self) -> Result<()> {
        self.keys(&["-k", "Down", "-k", "Return"])?;
        check("keyboard Dock app action once", || {
            Ok(self.ipc("dockStatus")?["activations"] == json!(["fixture-dock", "fixture-dock"]))
        })?;
        thread::sleep(Duration::from_millis(200));
        ensure(
            self.ipc("dockStatus")?["activations"] == json!(["fixture-dock", "fixture-dock"]),
            "Duplicate keyboard Dock action",
        )?;
        save(
            &self.output("dock-result-identity.json"),
            &json!({"dock":self.ipc("dockStatus")?,"launcher":self.ipc("resultsStatus")?}),
        )?;
        Ok(())
    }
}
