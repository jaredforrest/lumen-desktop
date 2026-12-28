use super::*;

#[derive(Default)]
struct Arguments {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    provider: Option<PathBuf>,
    output: Option<PathBuf>,
    assets: Option<PathBuf>,
    theme: String,
    native_frame: bool,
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
            Some("--mpris-provider") => {
                self.provider = Some(PathBuf::from(args.next().ok_or("Missing MPRIS provider")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--assets") => {
                self.assets = Some(PathBuf::from(args.next().ok_or("Missing assets")?))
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
            Some("--theme") => {
                self.theme = args.next().ok_or("Missing theme")?.to_string_lossy().into();
                require(
                    self.theme == "light" || self.theme == "dark",
                    "Invalid theme",
                )?;
            }
            Some("--native-frame") => {
                let value = args.next().ok_or("Missing native-frame mode")?;
                self.native_frame = match value.to_str() {
                    Some("on") => true,
                    Some("off") => false,
                    _ => return Err(fail("Invalid native-frame mode")),
                };
            }
            Some("--effects") => self.effects = true,
            Some("--inside") => self.inside = true,
            _ => return Err(fail("Unknown system-popover fixture option")),
        }
        Ok(())
    }
}

pub(super) fn options() -> Result<Options> {
    let mut flags = Arguments {
        theme: "dark".to_owned(),
        ..Arguments::default()
    };
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        flags.apply(arg, &mut args)?;
    }
    let Arguments {
        launcher,
        sway,
        provider,
        output,
        assets,
        theme,
        native_frame,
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
        provider: provider.ok_or("--mpris-provider required")?,
        output,
        assets,
        theme,
        native_frame,
        effects,
        inside,
    })
}
