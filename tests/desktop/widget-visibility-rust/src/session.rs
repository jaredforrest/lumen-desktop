use super::*;
#[derive(Default)]
struct Paths {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer_tool: Option<PathBuf>,
    calendar_runtime: Option<PathBuf>,
    output: Option<PathBuf>,
    assets: Option<PathBuf>,
}
impl Paths {
    fn apply(
        &mut self,
        arg: &std::ffi::OsStr,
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
            Some("--calendar-runtime") => {
                self.calendar_runtime = Some(PathBuf::from(
                    args.next().ok_or("Missing calendar runtime")?,
                ))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--assets") => {
                self.assets = Some(PathBuf::from(args.next().ok_or("Missing assets")?))
            }
            _ => return Err(fail("Unknown calendar-widget fixture option")),
        }
        Ok(())
    }
}
pub(super) fn options() -> Result<Options> {
    let mut paths = Paths::default();
    let mut effects = false;
    let mut inside = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--effects") => effects = true,
            Some("--inside") => inside = true,
            _ => paths.apply(&arg, &mut args)?,
        }
    }
    let Paths {
        launcher,
        sway,
        pointer_tool,
        calendar_runtime,
        output,
        assets,
    } = paths;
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
        calendar_runtime: calendar_runtime.ok_or("--calendar-runtime required")?,
        output,
        assets,
        effects,
        inside,
    })
}
#[path = "../../fixture-support/controls/isolated.rs"]
mod isolated;

pub(super) fn private_session() -> Result<()> {
    isolated::private_session("widget-visibility")
}
