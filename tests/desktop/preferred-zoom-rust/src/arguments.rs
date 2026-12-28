use super::*;

#[derive(Default)]
struct Arguments {
    source: Option<PathBuf>,
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    egl_vendor: Option<PathBuf>,
    effects: bool,
    rapid: bool,
    inside: bool,
    revision: String,
    parent_net: String,
}
impl Arguments {
    fn apply(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--source") => {
                self.source = Some(PathBuf::from(args.next().ok_or("Missing source")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--pointer") | Some("--pointer-tool") => {
                self.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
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
            Some("--egl-vendor") => {
                self.egl_vendor = Some(PathBuf::from(args.next().ok_or("Missing EGL vendor")?))
            }
            Some("--source-revision") => {
                self.revision = args
                    .next()
                    .ok_or("Missing revision")?
                    .to_string_lossy()
                    .into_owned()
            }
            Some("--parent-net") => {
                self.parent_net = args
                    .next()
                    .ok_or("Missing parent net")?
                    .to_string_lossy()
                    .into_owned()
            }
            Some("--effects") => self.effects = true,
            Some("--rapid") => self.rapid = true,
            Some("--inside") => self.inside = true,
            _ => return Err(fail(format!("Unknown option: {}", arg.to_string_lossy()))),
        }
        Ok(())
    }
}

impl Opt {
    pub(super) fn parse() -> Result<Self> {
        let mut flags = Arguments {
            ..Arguments::default()
        };
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            flags.apply(arg, &mut args)?;
        }
        let Arguments {
            source,
            output,
            launcher,
            sway,
            pointer,
            egl_vendor,
            effects,
            rapid,
            inside,
            revision,
            parent_net,
        } = flags;

        Ok(Self {
            source: if inside {
                PathBuf::from("/source")
            } else {
                source.unwrap_or(env::current_dir()?).canonicalize()?
            },
            output: output.ok_or("--output required")?,
            launcher: launcher.ok_or("--launcher required")?,
            sway: sway.ok_or("--sway required")?,
            pointer: pointer.ok_or("--pointer required")?,
            egl_vendor: egl_vendor
                .or_else(|| env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").map(PathBuf::from)),
            effects,
            rapid,
            inside,
            revision,
            parent_net,
        })
    }
}
