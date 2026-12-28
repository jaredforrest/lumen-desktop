use super::*;
#[derive(Default)]
struct Args {
    launcher: Option<PathBuf>,
    fixtures: Option<PathBuf>,
    sway: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    output: Option<PathBuf>,
    effects: bool,
    fontconfig: Option<PathBuf>,
    software_driver: Option<PathBuf>,
    source_revision: Option<String>,
    inside: bool,
}
pub(super) fn options() -> Result<Options> {
    let mut raw = Args::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        raw.accept(&arg, &mut args)?;
    }
    let Args {
        launcher,
        fixtures,
        sway,
        keyboard,
        output,
        effects,
        fontconfig,
        software_driver,
        source_revision,
        inside,
    } = raw;
    Ok(Options {
        launcher: launcher.ok_or("--launcher required")?,
        fixtures: fixtures.ok_or("--fixtures required")?,
        sway: sway.ok_or("--sway required")?,
        keyboard: keyboard.ok_or("--keyboard required")?,
        output: output.ok_or("--output required")?,
        effects,
        fontconfig,
        software_driver,
        source_revision,
        inside,
    })
}
impl Args {
    fn accept(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--fixtures") => {
                self.fixtures = Some(PathBuf::from(args.next().ok_or("Missing fixtures")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--keyboard") => {
                self.keyboard = Some(PathBuf::from(args.next().ok_or("Missing keyboard")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            _ => self.extra(arg, args)?,
        }
        Ok(())
    }
    fn extra(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--effects") => self.effects = true,
            Some("--source-revision") => {
                let value = args.next().ok_or("Missing source revision")?;
                let value = value.to_str().ok_or("Source revision must be text")?;
                require(
                    value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit()),
                    "Exact source revision required",
                )?;
                self.source_revision = Some(value.to_owned());
            }
            Some("--font-config") => {
                self.fontconfig = Some(PathBuf::from(
                    args.next().ok_or("Missing font configuration")?,
                ))
            }
            Some("--software-driver") => {
                self.software_driver =
                    Some(PathBuf::from(args.next().ok_or("Missing software driver")?))
            }
            Some("--inside") => self.inside = true,
            _ => return Err(fail("Unknown shortcut hints option")),
        }
        Ok(())
    }
}
