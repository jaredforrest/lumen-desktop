use super::*;

#[derive(Default)]
struct Arguments {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    output: Option<PathBuf>,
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
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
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
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--effects") => self.effects = true,
            Some("--inside") => self.inside = true,
            _ => return Err(fail("Unknown batch rename fixture option")),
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
        pointer,
        output,
        effects,
        inside,
    } = flags;
    Ok(Options {
        launcher: launcher.ok_or("--launcher required")?,
        sway: sway.ok_or("--sway required")?,
        pointer: pointer.ok_or("--pointer-tool required")?,
        output: output.ok_or("--output required")?,
        effects,
        inside,
    })
}
