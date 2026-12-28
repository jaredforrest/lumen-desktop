use super::*;

#[derive(Default)]
struct Arguments {
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    assets: Option<PathBuf>,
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
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing sway")?)),
            Some("--assets") => {
                self.assets = Some(PathBuf::from(args.next().ok_or("Missing assets")?))
            }
            Some("--inside") => self.inside = true,
            _ => return Err(fail("Unknown appearance fixture option")),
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
            output,
            launcher,
            sway,
            assets,
            inside,
        } = flags;
        Ok(Self {
            output: env::current_dir()?.join(output.ok_or("--output required")?),
            launcher: launcher.ok_or("--launcher required")?.canonicalize()?,
            sway: sway.ok_or("--sway required")?.canonicalize()?,
            assets,
            inside,
        })
    }
}
