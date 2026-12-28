use super::*;

#[derive(Default)]
struct Arguments {
    sway: Option<PathBuf>,
    launcher: Option<PathBuf>,
    output: Option<PathBuf>,
    pointer: Option<PathBuf>,
    assets: PathBuf,
    core_only: bool,
    inside: bool,
    effects: bool,
}
impl Arguments {
    fn apply(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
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
            Some("--pointer-tool") => {
                self.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
            }
            Some("--assets") => self.assets = PathBuf::from(args.next().ok_or("Missing assets")?),
            Some("--core-only") => self.core_only = true,
            Some("--inside") => self.inside = true,
            Some("--effects") => self.effects = true,
            _ => {
                return Err(fail(format!(
                    "Unknown window frame option: {}",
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
            pointer: env::var_os("LUMEN_TEST_POINTER").map(PathBuf::from),
            assets: env::current_dir()?.join("res/lumen-desktop/shell"),
            ..Arguments::default()
        };
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            flags.apply(arg, &mut args)?;
        }
        let Arguments {
            sway,
            launcher,
            output,
            pointer,
            assets,
            core_only,
            inside,
            effects,
        } = flags;
        let output = output.ok_or("--output required")?;
        Ok(Self {
            sway: sway.ok_or("--sway required")?,
            launcher,
            output: if output.is_absolute() {
                output
            } else {
                env::current_dir()?.join(output)
            },
            pointer: pointer.ok_or("--pointer-tool or LUMEN_TEST_POINTER required")?,
            assets,
            core_only,
            inside,
            effects,
        })
    }
}
