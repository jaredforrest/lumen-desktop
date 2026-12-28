use super::*;
impl Arguments {
    pub(super) fn validate(&self) -> Result<()> {
        self.validate_outcomes()?;
        self.new_document()?;
        self.picker()?;
        self.copy_export()?;
        self.history()?;
        self.formats()?;
        self.print()?;
        self.pdf()?;
        Ok(())
    }
    fn validate_outcomes(&self) -> Result<()> {
        ensure(
            ["writer", "sheet", "slides"].contains(&self.app.as_str()),
            "Invalid app",
        )?;
        ensure(
            ["cancel", "discard", "save"].contains(&self.writer_close_outcome.as_str()),
            "Invalid writer close outcome",
        )?;
        ensure(
            self.sheet_close_outcome.is_empty()
                || ["cancel", "discard", "save", "error"]
                    .contains(&self.sheet_close_outcome.as_str()),
            "Invalid sheet close outcome",
        )?;
        ensure(
            self.slides_close_outcome.is_empty()
                || ["cancel", "discard", "save"].contains(&self.slides_close_outcome.as_str()),
            "Invalid slides close outcome",
        )?;
        ensure(
            self.sheet_close_outcome.is_empty() || self.app == "sheet",
            "Spreadsheet close outcome requires the spreadsheet provider",
        )?;
        ensure(
            self.slides_close_outcome.is_empty() || self.app == "slides",
            "Presentation close outcome requires the presentation provider",
        )?;
        Ok(())
    }
    fn new_document(&self) -> Result<()> {
        ensure(
            !self.new_saveas
                || (self.dialog_tools.is_some()
                    && !self.close_probe
                    && self.sheet_close_outcome.is_empty()
                    && self.slides_close_outcome.is_empty()
                    && self.writer_close_outcome == "cancel"),
            "New SaveAs requires private dialog tools and a separate lifecycle scenario",
        )?;
        Ok(())
    }
    fn picker(&self) -> Result<()> {
        ensure(
            !self.picker_ownership
                || (self.app == "writer"
                    && self.dialog_tools.is_some()
                    && !self.new_saveas
                    && !self.close_probe
                    && self.writer_close_outcome == "cancel"),
            "Picker ownership requires writer and private dialog tools",
        )?;
        Ok(())
    }
    fn copy_export(&self) -> Result<()> {
        ensure(
            !self.copy_export_probe
                || (self.app == "writer"
                    && self.dialog_tools.is_some()
                    && self.at_spi_prefix.is_some()
                    && !self.picker_ownership
                    && !self.new_saveas
                    && !self.close_probe
                    && self.writer_close_outcome == "cancel"),
            "Copy export requires writer, private chooser and AT-SPI",
        )?;
        Ok(())
    }
    fn history(&self) -> Result<()> {
        ensure(
            !self.history_probe
                || (self.dialog_tools.is_some()
                    && self.at_spi_prefix.is_some()
                    && !self.copy_export_probe
                    && !self.picker_ownership
                    && !self.new_saveas
                    && !self.close_probe
                    && !self.document_probe
                    && !self.pdf_output
                    && self.writer_close_outcome == "cancel"
                    && self.sheet_close_outcome.is_empty()
                    && self.slides_close_outcome.is_empty()),
            "History requires its own document provider, private bus and accessibility fixture",
        )?;
        Ok(())
    }
    fn formats(&self) -> Result<()> {
        ensure(
            ["docx", "odt"].contains(&self.copy_export_format.as_str()),
            "Copy export format must be docx or odt",
        )?;
        ensure(
            [
                self.pdf_viewer.is_some(),
                self.xdg_tools.is_some(),
                self.mime_data.is_some(),
            ]
            .into_iter()
            .all(|value| value == self.pdf_viewer.is_some()),
            "PDF viewer requires browser, XDG tools and MIME data together",
        )?;
        Ok(())
    }
    fn print(&self) -> Result<()> {
        ensure(
            !self.document_probe
                || (self.app == "writer"
                    && self.dialog_tools.is_some()
                    && self.pdf_tools.is_some()
                    && !self.new_saveas
                    && !self.picker_ownership
                    && !self.close_probe
                    && self.writer_close_outcome == "cancel"),
            "Document Print probe requires writer, private chooser and PDF tools",
        )?;
        Ok(())
    }
    fn pdf(&self) -> Result<()> {
        ensure(
            !self.pdf_output
                || (["sheet", "slides"].contains(&self.app.as_str())
                    && self.dialog_tools.is_some()
                    && self.pdf_tools.is_some()
                    && !self.new_saveas
                    && !self.close_probe),
            "PDF output probe requires sheet/slides, private chooser and PDF tools",
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_requires_an_independent_provider_scenario() {
        let mut options = Arguments {
            history_probe: true,
            at_spi_prefix: Some("/synthetic/atspi".into()),
            dialog_tools: Some("/synthetic/chooser".into()),
            ..Arguments::default()
        };
        options.validate().unwrap();
        options.close_probe = true;
        assert!(options.validate().is_err());
        options.close_probe = false;
        options.at_spi_prefix = None;
        assert!(options.validate().is_err());
    }

    #[test]
    fn presentation_close_outcomes_are_provider_specific() {
        let mut options = Arguments {
            slides_close_outcome: "cancel".into(),
            ..Arguments::default()
        };
        assert!(options.validate().is_err());
        options.app = "slides".into();
        options.validate().unwrap();
        options.slides_close_outcome = "error".into();
        assert!(options.validate().is_err());
    }
}
