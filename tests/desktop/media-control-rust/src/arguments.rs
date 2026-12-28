use super::*;

#[derive(Default)]
struct Arguments {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer_tool: Option<PathBuf>,
    provider: Option<PathBuf>,
    atspi: Option<PathBuf>,
    output: Option<PathBuf>,
    assets: Option<PathBuf>,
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
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing sway")?)),
            Some("--pointer-tool") => {
                self.pointer_tool = Some(PathBuf::from(args.next().ok_or("Missing pointer tool")?))
            }
            Some("--provider") => {
                self.provider = Some(PathBuf::from(args.next().ok_or("Missing provider")?))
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
            Some("--atspi") => {
                self.atspi = Some(PathBuf::from(args.next().ok_or("Missing AT-SPI runtime")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--assets") => {
                self.assets = Some(PathBuf::from(args.next().ok_or("Missing assets")?))
            }
            Some("--effects") => self.effects = true,
            Some("--inside") => self.inside = true,
            _ => return Err(fail("Unknown media-control fixture option")),
        }
        Ok(())
    }
}

pub(super) fn options() -> Result<Options> {
    let mut flags = Arguments {
        ..Arguments::default()
    };
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        flags.apply(arg, &mut args)?;
    }
    let Arguments {
        launcher,
        sway,
        pointer_tool,
        provider,
        atspi,
        output,
        assets,
        effects,
        inside,
    } = flags;
    let output = output.ok_or("--output required")?;
    let output = if output.is_absolute() {
        output
    } else {
        env::current_dir()?.join(output)
    };
    Ok(Options {
        launcher: launcher.ok_or("--launcher required")?,
        sway: sway.ok_or("--sway required")?,
        pointer_tool: pointer_tool.ok_or("--pointer-tool required")?,
        provider: provider.ok_or("--provider required")?,
        atspi: atspi.ok_or("--atspi required")?,
        output,
        assets,
        effects,
        inside,
    })
}
