use super::*;

#[derive(Default)]
struct Arguments {
    sway: Option<PathBuf>,
    client: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    xwayland: Option<PathBuf>,
    output: Option<PathBuf>,
    egl_vendor: Option<PathBuf>,
    effects: bool,
    without_xres: bool,
    projection: bool,
    projection_groups: bool,
    transfer: bool,
    inside: bool,
    run: bool,
    parent_net: Option<String>,
    revision: Option<String>,
}
impl Arguments {
    fn apply(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--parent-net") => {
                self.parent_net = Some(
                    args.next()
                        .ok_or("Missing network identity")?
                        .into_string()
                        .map_err(|_| "Invalid network identity")?,
                )
            }
            Some("--revision") => {
                self.revision = Some(
                    args.next()
                        .ok_or("Missing source revision")?
                        .into_string()
                        .map_err(|_| "Invalid source revision")?,
                )
            }
            Some("--effects") => self.effects = true,
            Some("--without-xres") => self.without_xres = true,
            Some("--projection") => self.projection = true,
            Some("--transfer") => self.transfer = true,
            Some("--projection-groups") => {
                self.projection = true;
                self.projection_groups = true;
            }
            Some("--inside") => self.inside = true,
            Some("--run") => self.run = true,

            _ => self.path(arg, args)?,
        }
        Ok(())
    }
    fn path(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--client") => {
                self.client = Some(PathBuf::from(args.next().ok_or("Missing X11 client")?))
            }
            Some("--keyboard") => {
                self.keyboard = Some(PathBuf::from(args.next().ok_or("Missing keyboard")?))
            }
            Some("--xwayland") => {
                self.xwayland = Some(PathBuf::from(args.next().ok_or("Missing Xwayland")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--egl-vendor") => {
                self.egl_vendor = Some(PathBuf::from(args.next().ok_or("Missing EGL vendor")?))
            }
            _ => return Err(fail("Unknown Xwayland fixture option")),
        }
        Ok(())
    }
    fn resolve(self) -> Result<Options> {
        let Self {
            sway,
            client,
            keyboard,
            xwayland,
            output,
            egl_vendor,
            effects,
            without_xres,
            projection,
            projection_groups,
            transfer,
            inside,
            run,
            parent_net,
            revision,
        } = self;
        Ok(Options {
            sway: sway.ok_or("--sway required")?,
            client: client.ok_or("--client required")?,
            keyboard: keyboard.ok_or("--keyboard required")?,
            xwayland: xwayland.ok_or("--xwayland required")?,
            output: output.ok_or("--output required")?,
            egl_vendor,
            effects,
            without_xres,
            projection,
            projection_groups,
            transfer,
            inside,
            run,
            parent_net,
            revision,
        })
    }
}
pub(super) fn options() -> Result<Options> {
    let mut parsed = Arguments::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        parsed.apply(&arg, &mut args)?;
    }
    parsed.resolve()
}
