use super::*;
impl Arguments {
    pub(super) fn read() -> Result<Self> {
        let mut values = Self::default();
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            values.flags(&arg, &mut args)?;
        }
        values.validate()?;
        Ok(values)
    }
    fn flags(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--effects") => self.effects = true,
            Some("--close-probe") => self.close_probe = true,
            Some("--new-saveas") => self.new_saveas = true,
            Some("--picker-ownership") => self.picker_ownership = true,
            Some("--copy-export-probe") => self.copy_export_probe = true,
            Some("--history-probe") => self.history_probe = true,
            Some("--document-probe") => self.document_probe = true,
            Some("--pdf-output") => self.pdf_output = true,
            Some("--inside") => self.inside = true,
            _ => self.tools(arg, args)?,
        }
        Ok(())
    }
    fn tools(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--writer") => {
                self.writer = Some(PathBuf::from(args.next().ok_or("Missing writer")?))
            }
            Some("--sheet") => {
                self.sheet = Some(PathBuf::from(args.next().ok_or("Missing sheet")?))
            }
            Some("--slides") => {
                self.slides = Some(PathBuf::from(args.next().ok_or("Missing slides")?))
            }
            Some("--software-driver") => {
                self.software_driver = Some(PathBuf::from(args.next().ok_or("Missing driver")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--keyboard-tool") => {
                self.keyboard_tool = Some(PathBuf::from(args.next().ok_or("Missing keyboard")?))
            }
            _ => self.paths(arg, args)?,
        }
        Ok(())
    }
    fn paths(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--pointer-tool") => {
                self.pointer_tool = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--source") => {
                self.source = Some(PathBuf::from(args.next().ok_or("Missing source")?))
            }
            Some("--at-spi-prefix") => {
                self.at_spi_prefix =
                    Some(PathBuf::from(args.next().ok_or("Missing AT-SPI prefix")?))
            }
            Some("--dialog-tools") => {
                self.dialog_tools = Some(PathBuf::from(args.next().ok_or("Missing dialog tools")?))
            }
            _ => self.viewer_paths(arg, args)?,
        }
        Ok(())
    }
    fn viewer_paths(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--pdf-viewer") => {
                self.pdf_viewer = Some(PathBuf::from(args.next().ok_or("Missing PDF viewer")?))
            }
            Some("--xdg-tools") => {
                self.xdg_tools = Some(PathBuf::from(args.next().ok_or("Missing XDG tools")?))
            }
            Some("--mime-data") => {
                self.mime_data = Some(PathBuf::from(args.next().ok_or("Missing MIME data")?))
            }
            Some("--pdf-tools") => {
                self.pdf_tools = Some(PathBuf::from(args.next().ok_or("Missing PDF tools")?))
            }
            _ => self.outcomes(arg, args)?,
        }
        Ok(())
    }
    fn outcomes(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--sheet-close-outcome") => {
                self.sheet_close_outcome = args
                    .next()
                    .ok_or("Missing sheet outcome")?
                    .to_string_lossy()
                    .into_owned()
            }
            Some("--slides-close-outcome") => {
                self.slides_close_outcome = args
                    .next()
                    .ok_or("Missing slides outcome")?
                    .to_string_lossy()
                    .into_owned()
            }
            Some("--writer-close-outcome") => {
                self.writer_close_outcome = args
                    .next()
                    .ok_or("Missing writer outcome")?
                    .to_string_lossy()
                    .into_owned()
            }
            _ => self.metadata(arg, args)?,
        }
        Ok(())
    }
    fn metadata(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--app") => {
                self.app = args
                    .next()
                    .ok_or("Missing app")?
                    .to_string_lossy()
                    .into_owned()
            }
            Some("--copy-export-format") => {
                self.copy_export_format = args
                    .next()
                    .ok_or("Missing copy export format")?
                    .to_string_lossy()
                    .into_owned()
            }
            Some("--profiles-json") => {
                self.profiles_json = args
                    .next()
                    .ok_or("Missing profiles JSON")?
                    .to_string_lossy()
                    .into_owned()
            }
            Some("--source-sha") => {
                self.source_sha = args
                    .next()
                    .ok_or("Missing source SHA")?
                    .to_string_lossy()
                    .into_owned()
            }
            _ => {
                return Err(fail(format!(
                    "Unknown native office option: {}",
                    arg.to_string_lossy()
                )));
            }
        }
        Ok(())
    }
}
