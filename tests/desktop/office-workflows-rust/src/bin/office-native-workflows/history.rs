//! Physical captured history decisions and independent native process reopen.
use super::*;

impl Native {
    fn history_command(&mut self, name: &str, params: Value) -> Result<Value> {
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command("writer", name, Some(params))
    }
    fn history_state(&mut self) -> Result<Value> {
        Ok(self.app_ui()?["dialog"]["state"].clone())
    }
    fn history_content(&mut self) -> Result<Value> {
        live::snapshot(
            self.control.as_mut().ok_or("Control unavailable")?,
            "writer",
        )
    }
    fn history_same(&mut self, expected: &Value, source_hash: &str) -> Result<()> {
        ensure(
            self.history_content()? == *expected && sha(&self.source)? == source_hash,
            "History decision changed complete working content or saved source",
        )
    }
    fn history_click(&mut self, name: &str, button: bool, events: &[&str]) -> Result<()> {
        let is_history = self.app_ui()?["dialog"]["dialog"] == "versionHistory";
        self.captured_click(
            name,
            button,
            events,
            (
                is_history,
                "historyLastControl",
                "Visible document history dialog has no captured owned frame",
            ),
        )
    }
    pub(super) fn captured_click(
        &mut self,
        name: &str,
        button: bool,
        events: &[&str],
        (is_history, fact, message): (bool, &str, &str),
    ) -> Result<()> {
        let row = self.copy_button(name)?;
        ensure(
            !button
                || ["button", "push button", "role:43"]
                    .contains(&row["role"].as_str().unwrap_or("")),
            "Captured history action is not a button",
        )?;
        let a11y = self
            .a11y
            .as_ref()
            .ok_or("Private accessibility unavailable")?;
        let bounds = a11y.bounds_captured(&row)?;
        let dialog = self.history_bounds(bounds, is_history, message)?;
        let x = number(&self.window["rect"]["x"])? + number(&self.window["window_rect"]["x"])?;
        let y = number(&self.window["rect"]["y"])? + number(&self.window["window_rect"]["y"])?;
        self.set_fact(
            fact,
            json!({"row":row,"bounds":bounds,"origin":[x,y],"dialog":dialog}),
        );
        self.pointer_events(
            x + bounds.0 as f64 + bounds.2 as f64 / 2.,
            y + bounds.1 as f64 + bounds.3 as f64 / 2.,
            events,
        )
    }
    pub(super) fn history_bounds(
        &self,
        bounds: (i32, i32, i32, i32),
        is_history: bool,
        missing_frame: &str,
    ) -> Result<Option<(i32, i32, i32, i32)>> {
        let a11y = self
            .a11y
            .as_ref()
            .ok_or("Private accessibility unavailable")?;
        self.check_window_bounds(bounds)?;
        let frame = a11y.find_roles(
            self.pid as u32,
            "Version History",
            true,
            &["frame", "role:23"],
        )?;
        ensure(!is_history || frame.is_some(), missing_frame)?;
        let dialog = frame
            .as_ref()
            .map(|frame| a11y.bounds_captured(frame))
            .transpose()?;
        if let Some(frame) = dialog {
            ensure(
                bounds.0 >= frame.0
                    && bounds.1 >= frame.1
                    && bounds.0 + bounds.2 <= frame.0 + frame.2 + 1
                    && bounds.1 + bounds.3 <= frame.1 + frame.3 + 1,
                "History action is clipped outside its painted dialog",
            )?;
        }
        Ok(dialog)
    }
    fn history_open(&mut self) -> Result<()> {
        self.history_command("ui.backstage", json!({"value":true,"page":"info"}))?;
        self.history_click("Version History…", true, &["p", "r"])?;
        wait("actual document history dialog", || {
            Ok((self.app_ui()?["dialog"]["dialog"] == "versionHistory").then_some(()))
        })
    }
    fn history_select(&mut self, row: &Value) -> Result<()> {
        let id = row["id"].as_str().ok_or("History version identity")?;
        let label = format!(
            "{} · {} · {} words",
            row["label"].as_str().ok_or("History label")?,
            row["date"].as_str().ok_or("History date")?,
            row["words"]
        );
        self.history_click(&label, false, &["p", "r"])?;
        wait("exact stable version selection", || {
            Ok((self.history_state()?["selected"] == id).then_some(()))
        })
    }
    fn history_close(&mut self) -> Result<()> {
        self.history_click("Close", true, &["p", "r"])?;
        wait("physical history Close", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })
    }
    fn history_confirm(&mut self) -> Result<()> {
        self.history_click("Restore selected version…", true, &["p", "r"])?;
        wait("actual captured restore confirmation", || {
            Ok((self.history_state()?["confirm"] == true).then_some(()))
        })
    }
    fn history_release_pointer(&mut self) -> Result<()> {
        let stdin = self.processes[self.pointer.ok_or("Pointer unavailable")?]
            .0
            .stdin
            .as_mut()
            .ok_or("Pointer input unavailable")?;
        writeln!(stdin, "r")?;
        stdin.flush()?;
        Ok(())
    }
}

#[path = "history/reopen.rs"]
mod reopen;
#[path = "history/scenarios.rs"]
mod scenarios;

impl Native {
    fn check_window_bounds(&self, bounds: (i32, i32, i32, i32)) -> Result<()> {
        ensure(
            bounds.0 >= 0
                && bounds.1 >= 0
                && bounds.0 + bounds.2 <= number(&self.window["rect"]["width"])? as i32 + 1
                && bounds.1 + bounds.3 <= number(&self.window["rect"]["height"])? as i32 + 1,
            "History action falls outside its captured native window",
        )
    }
}
