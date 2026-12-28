use super::*;

#[derive(Default)]
struct Arguments {
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    lock: Option<PathBuf>,
    quickshell: Option<PathBuf>,
    constraint: Option<PathBuf>,
    output: Option<PathBuf>,
    private: Option<PathBuf>,
    fontconfig: Option<PathBuf>,
    software_driver: Option<PathBuf>,
    effects: bool,
    constraints_only: bool,
    inside: bool,
    parent_namespaces: Option<Value>,
}
impl Arguments {
    fn apply(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--pointer") => {
                self.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
            }
            Some("--keyboard") => {
                self.keyboard = Some(PathBuf::from(args.next().ok_or("Missing keyboard")?))
            }
            Some("--lock") => {
                self.lock = Some(PathBuf::from(args.next().ok_or("Missing lock client")?))
            }
            Some("--quickshell") => {
                self.quickshell = Some(PathBuf::from(args.next().ok_or("Missing Quickshell")?))
            }
            Some("--constraint-client") => {
                self.constraint = Some(PathBuf::from(
                    args.next().ok_or("Missing constraint client")?,
                ))
            }
            Some("--effects") => self.effects = true,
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
            Some("--private") => {
                self.private = Some(PathBuf::from(args.next().ok_or("Missing private runtime")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--constraints-only") => self.constraints_only = true,
            Some("--inside") => self.inside = true,
            Some("--font-config") => {
                self.fontconfig = Some(PathBuf::from(
                    args.next().ok_or("Missing font configuration")?,
                ))
            }
            Some("--software-driver") => {
                self.software_driver =
                    Some(PathBuf::from(args.next().ok_or("Missing software driver")?))
            }
            Some("--parent-namespaces") => {
                self.parent_namespaces = Some(serde_json::from_str(
                    args.next()
                        .ok_or("Missing parent namespaces")?
                        .to_str()
                        .ok_or("Invalid namespace text")?,
                )?)
            }
            _ => return Err(fail("Unknown edge-layouts fixture option")),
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
        sway,
        pointer,
        keyboard,
        lock,
        quickshell,
        constraint,
        output,
        private,
        fontconfig,
        software_driver,
        effects,
        constraints_only,
        inside,
        parent_namespaces,
    } = flags;
    Ok(Options {
        sway: sway.ok_or("--sway required")?,
        pointer: pointer.ok_or("--pointer required")?,
        keyboard: keyboard.ok_or("--keyboard required")?,
        lock: lock.ok_or("--lock required")?,
        quickshell,
        constraint,
        output: output.ok_or("--output required")?,
        private,
        effects,
        constraints_only,
        inside,
        fontconfig: fontconfig.ok_or("--font-config required")?,
        software_driver,
        parent_namespaces,
    })
}
