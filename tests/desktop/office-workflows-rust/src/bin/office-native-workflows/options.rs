use super::*;
impl Options {
    pub(super) fn parse() -> Result<Self> {
        let args = Arguments::read()?;
        let current = env::current_dir()?;
        let output = args.output.ok_or("--output required")?;
        Ok(Self {
            writer: args.writer.ok_or("--writer required")?,
            sheet: args.sheet.ok_or("--sheet required")?,
            slides: args.slides.ok_or("--slides required")?,
            software_driver: args.software_driver.ok_or("--software-driver required")?,
            sway: args.sway.ok_or("--sway required")?,
            keyboard_tool: args.keyboard_tool.ok_or("--keyboard-tool required")?,
            pointer_tool: args.pointer_tool.ok_or("--pointer-tool required")?,
            output: if output.is_absolute() {
                output
            } else {
                current.join(output)
            },
            source: args.source.unwrap_or(current),
            app: args.app,
            effects: args.effects,
            close_probe: args.close_probe,
            new_saveas: args.new_saveas,
            picker_ownership: args.picker_ownership,
            copy_export_probe: args.copy_export_probe,
            history_probe: args.history_probe,
            copy_export_format: args.copy_export_format,
            at_spi_prefix: args.at_spi_prefix,
            document_probe: args.document_probe,
            pdf_output: args.pdf_output,
            dialog_tools: args.dialog_tools,
            pdf_viewer: args.pdf_viewer,
            xdg_tools: args.xdg_tools,
            mime_data: args.mime_data,
            pdf_tools: args.pdf_tools,
            sheet_close_outcome: args.sheet_close_outcome,
            slides_close_outcome: args.slides_close_outcome,
            writer_close_outcome: args.writer_close_outcome,
            profiles_json: args.profiles_json,
            source_sha: args.source_sha,
            inside: args.inside,
        })
    }
    pub(super) fn app_binary(&self) -> &Path {
        match self.app.as_str() {
            "writer" => &self.writer,
            "sheet" => &self.sheet,
            _ => &self.slides,
        }
    }
    pub(super) fn name(&self) -> &'static str {
        match self.app.as_str() {
            "writer" => "wordcraft",
            "sheet" => "gridcraft",
            _ => "deckcraft",
        }
    }
    pub(super) fn extension(&self) -> &'static str {
        match self.app.as_str() {
            "writer" => "docx",
            "sheet" => "xlsx",
            _ => "pptx",
        }
    }
    pub(super) fn cli(&self) -> PathBuf {
        self.app_binary()
            .with_file_name(format!("{}-cli", self.name()))
    }
}
impl Default for Arguments {
    fn default() -> Self {
        Self {
            writer: None,
            sheet: None,
            slides: None,
            software_driver: None,
            sway: None,
            keyboard_tool: None,
            pointer_tool: None,
            output: None,
            source: None,
            app: "writer".to_owned(),
            effects: false,
            close_probe: false,
            new_saveas: false,
            picker_ownership: false,
            copy_export_probe: false,
            history_probe: false,
            copy_export_format: "docx".to_owned(),
            at_spi_prefix: env::var_os("LUMEN_TEST_AT_SPI").map(PathBuf::from),
            document_probe: false,
            pdf_output: false,
            dialog_tools: None,
            pdf_viewer: None,
            xdg_tools: None,
            mime_data: None,
            pdf_tools: None,
            sheet_close_outcome: String::new(),
            slides_close_outcome: String::new(),
            writer_close_outcome: "cancel".to_owned(),
            profiles_json: String::new(),
            source_sha: String::new(),
            inside: false,
        }
    }
}
