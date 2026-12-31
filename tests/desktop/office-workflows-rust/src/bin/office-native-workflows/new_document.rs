use super::*;
#[path = "title.rs"]
mod title;
impl Native {
    pub(super) fn new_saveas(&mut self) -> Result<()> {
        ensure(
            self.chooser.is_some(),
            "New SaveAs needs private dialog tools",
        )?;
        let expected = sha(&self.source)?;
        let marker = "Unsaved new document fixture";
        self.create_unsaved(marker)?;
        self.new_retained(&expected, marker)?;
        self.cancel_new_save(&expected, marker)?;
        self.invalid_new_location(&expected, marker)?;
        let saved = self.publish_new()?;
        self.check_new(&saved, &expected, marker)?;
        self.screenshot("unsaved-saved.png")?;
        self.set_fact("completedPaint", json!("unsaved-saved.png"));
        self.kill_window()?;
        wait("explicit later clean native close succeeds", || {
            Ok(self.native()?.is_none().then_some(()))
        })?;
        self.set_fact("nativeCloseCompleted", json!(true));
        self.checks.push("Later explicit SaveAs persists complete new document, preserves original source and permits \
            clean native close".into());
        Ok(())
    }
    fn create_unsaved(&mut self, marker: &str) -> Result<()> {
        let new_tool = match self.options.app.as_str() {
            "writer" => "new_document",
            "sheet" => "new_workbook",
            _ => "new_presentation",
        };
        self.tool(new_tool, None)?;
        match self.options.app.as_str() {
            "writer" => self.key(&["--", marker])?,
            "sheet" => {
                self.key(&["--", marker])?;
                self.key(&["-k", "Return"])?
            }
            _ => self.type_title(marker)?,
        }
        let content = wait("new document physical text acknowledged", || {
            let v = self.new_text()?;
            Ok(serde_json::to_string(&v)?.contains(marker).then_some(v))
        })?;
        self.set_fact("newUnsavedContent", content);
        Ok(())
    }
    fn cancel_new_save(&mut self, expected: &str, marker: &str) -> Result<()> {
        if self.options.app == "sheet" {
            self.kill_window()?;
            wait("new unsaved workbook native close decision", || {
                Ok((self.app_ui()?["dialog"]["name"] == "saveChanges").then_some(()))
            })?;
            self.pointer_events(693.0, 494.0, &["p", "r"])?;
        } else {
            self.key(&["-M", "ctrl", "-k", "s", "-m", "ctrl"])?;
        }
        let first = self.chooser()?;
        self.set_fact("newSaveAsChooser", first.clone());
        self.screenshot("unsaved-chooser.png")?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&first["id"])?;
        self.new_retained(&expected, marker)?;
        self.checks.push("New document actual standard SaveAs cancels physically while complete draft and original \
            saved file remain intact".into());
        Ok(())
    }
    fn invalid_new_location(&mut self, expected: &str, marker: &str) -> Result<()> {
        self.key(&["-M", "ctrl", "-k", "s", "-m", "ctrl"])?;
        let second = self.chooser()?;
        let before = self
            .owned_choosers()?
            .into_iter()
            .map(|n| n["id"].clone())
            .collect::<Vec<_>>();
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&[
            "--",
            &format!(
                "/source/missing-fixture-save-folder/book.{}",
                self.options.extension()
            ),
        ])?;
        self.key(&["-k", "Return"])?;
        let invalid = wait("standard chooser reports invalid location", || {
            Ok(self
                .owned_choosers()?
                .into_iter()
                .find(|n| !before.contains(&n["id"])))
        })?;
        self.set_fact("newSaveAsInvalidLocation", invalid.clone());
        self.screenshot("unsaved-chooser-error.png")?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&invalid["id"])?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&second["id"])?;
        self.new_retained(&expected, marker)?;
        self.checks.push(
            "New document invalid-location chooser error and physical cancellation preserve complete unsaved content"
                .into());
        Ok(())
    }
    fn publish_new(&mut self) -> Result<PathBuf> {
        self.key(&["-M", "ctrl", "-k", "s", "-m", "ctrl"])?;
        let third = self.chooser()?;
        let saved = self.out(&format!("new-unsaved.{}", self.options.extension()));
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["--", saved.to_str().ok_or("SaveAs path")?])?;
        self.key(&["-k", "Return"])?;
        self.chooser_absent(&third["id"])?;
        wait(
            "explicit standard SaveAs writes generated native document",
            || Ok(saved.is_file().then_some(())),
        )?;
        Ok(saved)
    }
    fn check_new(&mut self, saved: &Path, expected: &str, marker: &str) -> Result<()> {
        let persisted = match self.options.app.as_str() {
            "writer" => formats::writer(&saved)?,
            "sheet" => formats::spreadsheet(&saved)?,
            _ => formats::presentation(&saved)?,
        };
        ensure(
            serde_json::to_string(&persisted)?.contains(marker) && sha(&self.source)? == expected,
            "SaveAs content or original source differs",
        )?;
        let info = wait("new SaveAs document acknowledged clean", || {
            let v = self.control_command(if self.options.app == "writer" {
                "file.info"
            } else {
                "document.inspect"
            })?;
            Ok((v["path"] == saved.display().to_string() && v["dirty"] == false).then_some(v))
        })?;
        self.set_fact(
            "newSaveAsResult",
            json!({"path":saved,"sha256":sha(&saved)?,"document":persisted,"live":info}),
        );
        Ok(())
    }
}
