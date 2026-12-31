use super::*;
impl Native {
    pub(super) fn sheet_close(&mut self) -> Result<()> {
        let expected = sha(&self.source)?;
        let marker = "Unsaved provider close fixture";
        let first = self.facts["closeProbeUi"]["dialog"].clone();
        self.sheet_escape(&expected, marker, &first)?;
        self.sheet_find(&expected, marker)?;
        self.sheet_prompt(&first)?;
        let outcome = self.options.sheet_close_outcome.clone();
        let failed_message = self.sheet_decision(outcome.as_str())?;
        if outcome == "cancel" || outcome == "error" {
            if outcome == "error" {
                self.verify_save_error(failed_message)?;
            }
            wait("spreadsheet close confirmation retires", || {
                Ok(self.app_ui()?["dialog"].is_null().then_some(()))
            })?;
            self.sheet_retained(&expected, marker)?;
        } else {
            self.verify_release(
                &expected,
                marker,
                &outcome,
                "physical spreadsheet close releases captured document",
                "Spreadsheet close persisted wrong content",
            )?;
        }
        self.set_fact(
            "spreadsheetCloseOutcome",
            json!({"choice":outcome,"savedSha256":sha(&self.source)?,"tree":self.tree()?}),
        );
        self.checks.push(
            format!(
                "Physical spreadsheet {outcome} has independently validated saved-file and captured-document outcome"));
        Ok(())
    }
    pub(super) fn sheet_retained(&mut self, expected: &str, marker: &str) -> Result<()> {
        let cell = self.tool("get_cell", Some(json!({"cell":"Summary!C2"})))?;
        ensure(
            self.native()?.is_some()
                && self.control_command("document.inspect")?["dirty"] == true
                && serde_json::to_string(&cell)?.contains(marker)
                && sha(&self.source)? == expected,
            "Spreadsheet dirty document not retained",
        )
    }
    fn sheet_escape(&mut self, expected: &str, marker: &str, first: &Value) -> Result<()> {
        ensure(
            first["name"] == "saveChanges" && first["values"]["uid"].as_i64().is_some(),
            "Spreadsheet close prompt missing",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("physical Escape cancels spreadsheet native close", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.sheet_retained(&expected, marker)?;
        self.checks.push(
            "Physical Escape preserves complete unsaved spreadsheet content and saved source after native close"
                .into());
        Ok(())
    }
    fn sheet_find(&mut self, expected: &str, marker: &str) -> Result<()> {
        self.key(&["-M", "ctrl", "-k", "f", "-m", "ctrl"])?;
        wait("physical Find opens unrelated spreadsheet dialog", || {
            Ok((self.app_ui()?["dialog"]["name"] == "find").then_some(()))
        })?;
        self.kill_window()?;
        thread::sleep(Duration::from_millis(200));
        ensure(
            self.native()?.is_some() && self.app_ui()?["dialog"]["name"] == "find",
            "Find dialog did not cancel close",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("physical Escape dismisses unrelated dialog", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.sheet_retained(&expected, marker)?;
        self.checks.push(
            "Native close during unrelated dialog is canceled without changing captured document"
                .into(),
        );
        Ok(())
    }
    fn sheet_prompt(&mut self, first: &Value) -> Result<()> {
        self.kill_window()?;
        let dialog = wait("second captured spreadsheet native close prompts", || {
            let ui = self.app_ui()?;
            Ok(ui["dialog"].is_object().then_some(ui))
        })?;
        ensure(
            dialog["dialog"]["values"]["uid"] == first["values"]["uid"],
            "Spreadsheet close prompt changed owner",
        )?;
        Ok(())
    }
    fn sheet_decision(&mut self, outcome: &str) -> Result<Option<Result<Value>>> {
        if outcome == "error" {
            fs::set_permissions("/artifacts", fs::Permissions::from_mode(0o500))?;
        }
        let action = self.pointer_events(
            match outcome {
                "cancel" => 642.0,
                "discard" => 574.0,
                _ => 693.0,
            },
            494.0,
            &["p", "r"],
        );
        let failed_message = if outcome == "error" && action.is_ok() {
            Some(wait(
                "failed physical spreadsheet Save reports error",
                || {
                    let ui = self.app_ui()?;
                    Ok((!ui["message"].is_null()).then_some(ui["message"].clone()))
                },
            ))
        } else {
            None
        };
        if outcome == "error" {
            fs::set_permissions("/artifacts", fs::Permissions::from_mode(0o700))?;
        }
        action?;
        Ok(failed_message)
    }
}
impl Native {
    fn verify_save_error(&mut self, failed_message: Option<Result<Value>>) -> Result<()> {
        let message = failed_message.ok_or("Failed save message absent")??;
        self.set_fact("failedCloseSaveMessage", message.clone());
        self.kill_window()?;
        thread::sleep(Duration::from_millis(200));
        ensure(
            self.native()?.is_some() && self.app_ui()?["message"] == message,
            "Failed save message lost",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("physical Escape dismisses failed-save message", || {
            Ok(self.app_ui()?["message"].is_null().then_some(()))
        })?;
        Ok(())
    }
}
