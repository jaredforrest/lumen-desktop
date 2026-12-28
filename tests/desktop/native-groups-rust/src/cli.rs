use super::*;

pub(super) fn options() -> Result<Options> {
    let mut args_in = Arguments::default();

    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some(
                "selector"
                | "membership"
                | "window-groups"
                | "presentation"
                | "desktop-transfer"
                | "desktop-transfer-unsupported"
                | "desktop-transfer-layer",
            ) => args_in.scenario = Some(arg.to_string_lossy().into_owned()),
            Some("--effects") => args_in.effects = true,
            _ => args_in.path_option(arg, &mut args)?,
        }
    }
    args_in.resolve()
}
#[derive(Default)]
struct Arguments {
    scenario: Option<String>,
    effects: bool,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    client: Option<PathBuf>,
    pointer: Option<PathBuf>,
    locker: Option<PathBuf>,
    output: Option<PathBuf>,
}
impl Arguments {
    fn resolve(self) -> Result<Options> {
        let Self {
            scenario,
            effects,
            launcher,
            sway,
            client,
            pointer,
            locker,
            output,
        } = self;
        let output = output.ok_or("Missing output")?;
        let output = if output.is_absolute() {
            output
        } else {
            env::current_dir()?.join(output)
        };
        Ok(Options {
            scenario: scenario.ok_or("Select selector, membership or window-groups")?,
            effects,
            launcher: launcher.ok_or("Missing launcher")?,
            sway: sway.ok_or("Missing compositor")?,
            client: client.ok_or("Missing client")?,
            pointer: pointer.ok_or("Missing pointer")?,
            locker: locker.ok_or("Missing locker")?,
            output,
        })
    }
}
impl Arguments {
    fn path_option(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--launcher") => self.launcher = Some(value(args, "Missing launcher")?),
            Some("--sway") => self.sway = Some(value(args, "Missing compositor")?),
            Some("--client") => self.client = Some(value(args, "Missing client")?),
            Some("--keyboard") => {
                let _ = args.next().ok_or("Missing keyboard")?;
            }
            Some("--pointer-tool") => self.pointer = Some(value(args, "Missing pointer")?),
            Some("--locker") => self.locker = Some(value(args, "Missing locker")?),
            Some("--output") => self.output = Some(value(args, "Missing output")?),
            _ => return Err(fail(format!("Unknown option {}", arg.to_string_lossy()))),
        }
        Ok(())
    }
}

fn value(args: &mut impl Iterator<Item = std::ffi::OsString>, error: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(args.next().ok_or_else(|| fail(error))?))
}
