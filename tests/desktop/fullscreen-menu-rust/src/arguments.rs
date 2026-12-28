use super::*;

#[derive(Default)]
struct Arguments {
    source: Option<PathBuf>,
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
impl Arguments {
    fn apply(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--source") => {
                self.source = Some(PathBuf::from(args.next().ok_or("Missing source")?))
            }
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            _ => self.switch(arg, args)?,
        }
        Ok(())
    }
    fn switch(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--pointer-tool") => {
                self.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
            }
            Some("--effects") => self.effects = true,
            Some("--inside") => self.inside = true,
            _ => {
                return Err(fail(format!(
                    "Unknown fullscreen menu option: {}",
                    arg.to_string_lossy()
                )));
            }
        }
        Ok(())
    }
}

impl Options {
    pub(super) fn parse() -> Result<Self> {
        let mut flags = Arguments {
            ..Arguments::default()
        };
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            flags.apply(arg, &mut args)?;
        }
        let Arguments {
            source,
            output,
            launcher,
            sway,
            pointer,
            effects,
            inside,
        } = flags;
        Ok(Self {
            output: env::current_dir()?.join(output.ok_or("--output required")?),
            source: source.unwrap_or(env::current_dir()?).canonicalize()?,
            launcher: launcher.ok_or("--launcher required")?.canonicalize()?,
            sway: sway.ok_or("--sway required")?.canonicalize()?,
            pointer: pointer.ok_or("--pointer-tool required")?.canonicalize()?,
            effects,
            inside,
        })
    }
}
