use super::*;
#[derive(Default)]
struct Arguments {
    scenario: Option<String>,
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer_tool: Option<PathBuf>,
    atspi: Option<PathBuf>,
    exporter: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
impl Options {
    pub fn parse() -> Result<Self> {
        let mut options = Arguments::default();
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            options.apply(arg, &mut args)?;
        }
        let Arguments {
            scenario,
            output,
            launcher,
            sway,
            pointer_tool,
            atspi,
            exporter,
            effects,
            inside,
        } = options;
        let output = output.ok_or("--output is required")?;
        let output = if output.is_absolute() {
            output
        } else {
            env::current_dir()?.join(output)
        };
        Ok(Self {
            scenario: scenario.ok_or("Menu scenario is required")?,
            output,
            launcher: launcher.ok_or("--launcher is required")?.canonicalize()?,
            sway: sway.ok_or("--sway is required")?.canonicalize()?,
            pointer_tool: pointer_tool
                .ok_or("--pointer-tool is required")?
                .canonicalize()?,
            atspi: atspi.ok_or("--at-spi-prefix is required")?.canonicalize()?,
            exporter: exporter.map(|path| path.canonicalize()).transpose()?,
            effects,
            inside,
        })
    }
}
impl Arguments {
    fn apply(&mut self, arg: OsString, args: &mut impl Iterator<Item = OsString>) -> Result<()> {
        match arg.to_str() {
            Some("menubar" | "keyboard") => {
                self.scenario = Some(arg.to_string_lossy().into_owned())
            }
            Some("--effects") => self.effects = true,
            Some("--inside") => self.inside = true,
            _ => return self.path(arg, args),
        }
        Ok(())
    }
    fn path(&mut self, arg: OsString, args: &mut impl Iterator<Item = OsString>) -> Result<()> {
        match arg.to_str() {
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--pointer-tool") => {
                self.pointer_tool = Some(PathBuf::from(args.next().ok_or("Missing pointer tool")?))
            }
            Some("--at-spi-prefix") => {
                self.atspi = Some(PathBuf::from(args.next().ok_or("Missing AT-SPI prefix")?))
            }
            Some("--exporter") => {
                self.exporter = Some(PathBuf::from(args.next().ok_or("Missing exporter")?))
            }

            _ => return Err(fail(format!("Unknown argument: {}", arg.to_string_lossy()))),
        }
        Ok(())
    }
}
