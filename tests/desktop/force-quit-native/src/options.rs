use super::*;
#[derive(Default)]
struct Paths {
    sway: Option<PathBuf>,
    wtype: Option<PathBuf>,
    source: Option<PathBuf>,
    output: Option<PathBuf>,
    broker: Option<PathBuf>,
    software_driver: Option<PathBuf>,
    keyboard: Option<PathBuf>,
}
impl Paths {
    fn apply(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--sway") => {
                self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway path")?))
            }
            Some("--wtype") => {
                self.wtype = Some(PathBuf::from(args.next().ok_or("Missing keyboard path")?))
            }
            Some("--shell-source") => {
                self.source = Some(PathBuf::from(args.next().ok_or("Missing shell source")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output path")?))
            }
            Some("--broker") => {
                self.broker = Some(PathBuf::from(args.next().ok_or("Missing broker path")?))
            }
            Some("--software-driver") => {
                self.software_driver =
                    Some(PathBuf::from(args.next().ok_or("Missing software driver")?))
            }
            Some("--keyboard") => {
                self.keyboard = Some(PathBuf::from(
                    args.next().ok_or("Missing physical keyboard")?,
                ))
            }
            _ => return Err(fail("Unknown Force Quit fixture option")),
        }
        Ok(())
    }
}
pub(super) fn options() -> Result<Options> {
    let mut paths = Paths::default();
    let mut inside = false;
    let mut acceptance = false;
    let mut effects = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--inside") => inside = true,
            Some("--acceptance") => acceptance = true,
            Some("--effects") => effects = true,
            _ => paths.apply(&arg, &mut args)?,
        }
    }
    let Paths {
        sway,
        wtype,
        source,
        output,
        broker,
        software_driver,
        keyboard,
    } = paths;
    Ok(Options {
        sway: sway.ok_or("Missing Sway")?,
        wtype: wtype.ok_or("Missing keyboard")?,
        source: source.ok_or("Missing shell source")?,
        output: output.ok_or("Missing output")?,
        inside,
        acceptance,
        broker,
        effects,
        software_driver,
        keyboard,
    })
}
