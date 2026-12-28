use super::*;
impl Native {
    pub(super) fn held_revision(&mut self, original: &str) -> Result<()> {
        self.hold_print("presentation Save PDF control before revision")?;
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "slides",
                "slide.notes",
                Some(json!({"index":0,"text":"Revision while captured PDF control is held"})),
            )?;
        wait("changed presentation retires Print dialog", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        let before = self.slide_snapshot()?;
        self.pointer_events(854.0, 528.0, &["r"])?;
        let after = self.slide_snapshot()?;
        ensure(
            before == after && self.owned_choosers()?.is_empty() && sha(&self.source)? == original,
            "Held Save PDF release after revision mutated document",
        )?;
        self.checks
            .push("Presentation revision retires a held PDF action before release".into());
        Ok(())
    }
    pub(super) fn held_replacement(&mut self, original: &str) -> Result<()> {
        self.hold_print("presentation Save PDF control before replacement")?;
        self.tool("new_presentation", None)?;
        wait("replacement presentation retires old Print dialog", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        let before = self.slide_snapshot()?;
        self.pointer_events(854.0, 528.0, &["r"])?;
        let after = self.slide_snapshot()?;
        ensure(
            before == after
                && self.owned_choosers()?.is_empty()
                && sha(&self.source)? == original
                && self.control_command("document.inspect")?["path"]
                    != self.source.display().to_string(),
            "Held Save PDF release after replacement touched bystander",
        )?;
        self.checks.push(
            "Replacing presentation retires held PDF action without opening a chooser".into(),
        );
        Ok(())
    }
    pub(super) fn no_pages(&mut self, original: &str) -> Result<()> {
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "slides",
                "slide.hide",
                Some(json!({"index":0,"hidden":true})),
            )?;
        let before = self.slide_snapshot()?;
        let empty = self.empty_pdf_attempt()?;
        ensure(
            !empty.exists() && sha(&self.source)? == original && self.slide_snapshot()? == before,
            "No-page PDF error published output or changed document",
        )?;
        self.key(&["-k", "Escape"])?;
        self.checks
            .push("No printable pages reports provider error before output publication".into());
        Ok(())
    }
    fn empty_pdf_attempt(&mut self) -> Result<PathBuf> {
        let picker = self.provider_pdf_open()?;
        let empty = self.out("no-printable-pages.pdf");
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["--", empty.to_str().ok_or("Empty PDF path")?])?;
        self.key(&["-k", "Return"])?;
        self.chooser_absent(&picker["id"])?;
        wait("PDF renderer reports no printable slides", || {
            Ok(self.app_ui()?["status"]
                .as_str()
                .unwrap_or("")
                .to_lowercase()
                .contains("no slides")
                .then_some(()))
        })?;
        self.screenshot("provider-pdf-no-pages-error.png")?;
        Ok(empty)
    }
}
impl Native {
    fn slide_snapshot(&mut self) -> Result<Value> {
        live::snapshot(
            self.control.as_mut().ok_or("Control unavailable")?,
            "slides",
        )
    }
    fn hold_print(&mut self, label: &str) -> Result<()> {
        self.key(&["-M", "ctrl", "-k", "p", "-m", "ctrl"])?;
        wait(label, || {
            Ok((!self.app_ui()?["dialog"].is_null()).then_some(()))
        })?;
        self.pointer_events(854.0, 528.0, &["p"])
    }
}
