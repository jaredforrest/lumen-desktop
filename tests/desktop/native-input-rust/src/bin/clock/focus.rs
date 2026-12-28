use super::*;

impl Clock {
    pub(super) fn focus_target(&mut self) -> Result<i64> {
        let owned = wait("exact private return window", 15, || self.client_node())?;
        let id = owned["id"].as_i64().ok_or("return id")?;
        self.f
            .call("swaymsg", &[&format!("[con_id={id}]"), "focus"])?;
        wait("native return focus", 15, || {
            Ok(self.client_node()?.filter(|v| v["focused"] == true))
        })?;
        wait("actual installed clock owner", 15, || {
            Ok(self.state()?["ready"].as_bool().filter(|v| *v))
        })?;
        Ok(id)
    }
}

fn verify_layout(v: &Value) -> Result<()> {
    let l = &v["bar"]["layout"];
    let get = |k| {
        l[k].as_f64()
            .ok_or_else(|| fail(format!("Layout {k} missing: {l}")))
    };
    ensure(
        get("panelWidth")? > 0.
            && get("panelHeight")? > 0.
            && get("x")? >= 0.
            && get("y")? >= 0.
            && get("x")? + get("panelWidth")? <= get("width")? + 2.
            && get("y")? + get("panelHeight")? <= get("height")? + 2.,
        format!("Clock panel offscreen: {l}"),
    )
}

impl Clock {
    pub(super) fn toggle(&mut self) -> Result<()> {
        self.click(true)?;
        let v = wait(
            "first physical clock click opens populated surface",
            15,
            || self.opened(),
        )?;
        verify_layout(&v)?;

        self.f.capture(&self.f.out.join("clock-open.png"), &[])?;
        fs::write(
            self.f.out.join("opened-state.json"),
            serde_json::to_vec_pretty(&v)?,
        )?;
        self.checks.push(
            "First actual clock press/release opens measured notification and calendar surface",
        );
        self.click(false)?;
        wait("second physical clock click closes", 15, || self.closed())?;
        self.f
            .capture(&self.f.out.join("clock-second-click.png"), &[])?;
        self.checks
            .push("Second actual clock press/release dismisses the existing surface");
        Ok(())
    }
}

impl Clock {
    pub(super) fn dismiss_outside(&mut self, id: i64) -> Result<()> {
        self.click(true)?;
        wait("physical reopen", 15, || self.opened())?;
        self.cursor(100, 600)?;
        self.f.write(self.pointer, "p\nr\n")?;
        wait("actual outside press dismissal", 15, || self.closed())?;
        self.f.capture(&self.f.out.join("clock-outside.png"), &[])?;
        wait("exact pre-popup window focus", 15, || {
            Ok(self
                .client_node()?
                .filter(|v| v["id"] == id && v["focused"] == true))
        })?;
        self.checks
            .push("Outside physical click dismisses and restores exact native window focus");
        Ok(())
    }
}

impl Clock {
    pub(super) fn dismiss_escape(&mut self, id: i64) -> Result<()> {
        self.click(true)?;
        wait("physical reopen for Escape", 15, || self.opened())?;
        self.f.call("wtype", &["-k", "Escape"])?;
        wait("physical Escape", 15, || self.closed())?;
        wait("exact native focus after Escape", 15, || {
            Ok(self
                .client_node()?
                .filter(|v| v["id"] == id && v["focused"] == true))
        })?;
        self.checks
            .push("Physical Escape dismisses populated surface and restores captured native focus");
        Ok(())
    }
}
