//! Physical workbook/presentation history decisions in owned native processes.
use super::*;
const WORKING: &str = "Newer unsaved history working marker";
const LATER: &str = "Newer unsaved history working marker Revision after held restore";
impl Native {
    fn provider_history_command(&mut self, name: &str, p: Value) -> Result<Value> {
        self.control
            .as_mut()
            .ok_or("Private control unavailable")?
            .command(&self.options.app, name, Some(p))
    }
    fn provider_history_state(&mut self) -> Result<Value> {
        let ui = self.app_ui()?;
        Ok(if self.options.app == "sheet" {
            ui["dialog"]["history"].clone()
        } else {
            ui["history"].clone()
        })
    }
    fn provider_history_content(&mut self) -> Result<Value> {
        live::snapshot(
            self.control.as_mut().ok_or("Private control unavailable")?,
            &self.options.app,
        )
    }
    fn provider_history_same(&mut self, expected: &Value, source_hash: &str) -> Result<()> {
        ensure(
            self.provider_history_content()? == *expected && sha(&self.source)? == source_hash,
            "History decision changed supported working projection or saved source",
        )
    }
    fn provider_history_edit(&mut self, text: &str) -> Result<()> {
        if self.options.app == "sheet" {
            self.provider_history_command("cell.set", json!({"cell":"A1","input":text}))?;
        } else {
            self.provider_history_command("slide.notes", json!({"index":0,"text":text}))?;
        }
        Ok(())
    }
    fn provider_history_click(&mut self, name: &str, button: bool, events: &[&str]) -> Result<()> {
        let is_history = !self.provider_history_state()?.is_null();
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
        let dialog = self.history_bounds(
            bounds,
            is_history,
            "Visible history dialog has no captured owned frame",
        )?;
        let x = number(&self.window["rect"]["x"])? + number(&self.window["window_rect"]["x"])?;
        let y = number(&self.window["rect"]["y"])? + number(&self.window["window_rect"]["y"])?;
        self.set_fact(
            "providerHistoryLastControl",
            json!({"row":row,"bounds":bounds,"origin":[x,y],"dialog":dialog}),
        );
        self.pointer_events(
            x + bounds.0 as f64 + bounds.2 as f64 / 2.,
            y + bounds.1 as f64 + bounds.3 as f64 / 2.,
            events,
        )
    }
    fn provider_history_open(&mut self) -> Result<()> {
        self.provider_history_click("File", false, &["p", "r"])?;
        self.provider_history_click("Version History…", true, &["p", "r"])?;
        wait("actual provider File history route", || {
            let ui = self.app_ui()?;
            Ok((if self.options.app == "sheet" {
                ui["dialog"]["name"] == "history"
            } else {
                ui["dialog"] == "history"
            })
            .then_some(()))
        })
    }
    fn provider_history_select(&mut self, row: &Value) -> Result<()> {
        let id = row["id"].as_str().ok_or("History stable identity")?;
        let label = format!(
            "{} · {} · {}",
            row["label"].as_str().ok_or("History label")?,
            row["date"].as_str().ok_or("History date")?,
            row["summary"].as_str().ok_or("History summary")?
        );
        self.provider_history_click(&label, false, &["p", "r"])?;
        wait("actual provider stable version selected", || {
            Ok((self.provider_history_state()?["selected"] == id).then_some(()))
        })
    }
    fn provider_history_close(&mut self) -> Result<()> {
        self.provider_history_click("Close", true, &["p", "r"])?;
        wait("physical provider history Close", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })
    }
    fn provider_history_confirm(&mut self) -> Result<()> {
        self.provider_history_click("Restore selected version…", true, &["p", "r"])?;
        wait("actual provider restore confirmation", || {
            Ok((self.provider_history_state()?["confirm"] == true).then_some(()))
        })
    }
    fn provider_history_release(&mut self) -> Result<()> {
        let input = self.processes[self.pointer.ok_or("Pointer unavailable")?]
            .0
            .stdin
            .as_mut()
            .ok_or("Pointer input unavailable")?;
        writeln!(input, "r")?;
        input.flush()?;
        Ok(())
    }
    fn provider_history_recovery(&mut self) -> Result<()> {
        let state = self.provider_history_state()?;
        let text = state["preview"]
            .as_str()
            .ok_or("Recovery preview missing")?;
        ensure(
            text.contains(WORKING) && text.contains("Revision after held restore"),
            "Recovery browser lost replaced working content",
        )
    }
}

#[path = "provider_history/reopen.rs"]
mod reopen;
#[path = "provider_history/scenarios.rs"]
mod scenarios;
