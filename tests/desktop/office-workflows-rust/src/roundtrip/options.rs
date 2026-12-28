use super::*;

#[derive(Default)]
struct Arguments {
    writer: Option<PathBuf>,
    sheet: Option<PathBuf>,
    slides: Option<PathBuf>,
    pdf_tools: Option<PathBuf>,
    output: Option<PathBuf>,
    source: Option<PathBuf>,
    inside: bool,
    source_sha: String,
}
impl Arguments {
    fn parse() -> Result<Self> {
        let mut values = Self::default();
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            values.read_option(arg, &mut args)?;
        }
        Ok(values)
    }
    fn read_option(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--inside") => self.inside = true,
            Some("--source-sha") => {
                self.source_sha = args
                    .next()
                    .ok_or("Missing source SHA")?
                    .to_string_lossy()
                    .into_owned()
            }
            _ => self.read_path(arg, args)?,
        }
        Ok(())
    }

    fn read_path(
        &mut self,
        arg: std::ffi::OsString,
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
            Some("--pdf-tools") => {
                self.pdf_tools = Some(PathBuf::from(args.next().ok_or("Missing PDF tools")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--source") => {
                self.source = Some(PathBuf::from(args.next().ok_or("Missing source")?))
            }
            _ => {
                return Err(error(format!(
                    "Unknown office workflow option: {}",
                    arg.to_string_lossy()
                )));
            }
        }
        Ok(())
    }
}
impl Options {
    pub(super) fn parse() -> Result<Self> {
        let Arguments {
            writer,
            sheet,
            slides,
            pdf_tools,
            output,
            source,
            inside,
            source_sha,
        } = Arguments::parse()?;
        let current = env::current_dir()?;
        let output = output.ok_or("--output required")?;
        Ok(Self {
            writer: writer.ok_or("--writer required")?,
            sheet: sheet.ok_or("--sheet required")?,
            slides: slides.ok_or("--slides required")?,
            pdf_tools: pdf_tools.ok_or("--pdf-tools required")?,
            output: if output.is_absolute() {
                output
            } else {
                current.join(output)
            },
            source: source.unwrap_or(current),
            inside,
            source_sha,
        })
    }
    pub(super) fn app(&self, name: &str) -> Result<&Path> {
        match name {
            "writer" => Ok(&self.writer),
            "sheet" => Ok(&self.sheet),
            "slides" => Ok(&self.slides),
            _ => Err(error("Unknown office provider")),
        }
    }
    pub(super) fn extension(name: &str) -> Result<&'static str> {
        match name {
            "writer" => Ok("docx"),
            "sheet" => Ok("xlsx"),
            "slides" => Ok("pptx"),
            _ => Err(error("Unknown office provider")),
        }
    }
    pub(super) fn pdf_tool(&self, name: &str) -> PathBuf {
        self.pdf_tools.join("bin").join(name)
    }
}
