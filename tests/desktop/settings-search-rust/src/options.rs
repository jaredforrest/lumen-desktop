use super::*;
#[derive(Default)]
struct Arguments {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    output: Option<PathBuf>,
    effects: bool,
    inside: bool,
    revision: String,
    parent_net: String,
    egl: Option<PathBuf>,
}
pub(super) fn options() -> Result<Options> {
    let mut raw = Arguments::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        raw.accept(&arg, &mut args)?;
    }
    raw.resolve()
}
impl Arguments {
    fn accept(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => {
                self.sway = Some(PathBuf::from(args.next().ok_or("Missing compositor")?))
            }
            Some("--pointer-tool") => {
                self.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer tool")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--effects") => self.effects = true,
            Some("--inside") => self.inside = true,
            _ => self.session(arg, args)?,
        }
        Ok(())
    }
    fn session(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--source-revision") => {
                self.revision = args
                    .next()
                    .ok_or("Missing revision")?
                    .to_string_lossy()
                    .into()
            }
            Some("--parent-net") => {
                self.parent_net = args
                    .next()
                    .ok_or("Missing net namespace")?
                    .to_string_lossy()
                    .into()
            }
            Some("--egl-vendor") => {
                self.egl = Some(PathBuf::from(args.next().ok_or("Missing EGL vendor")?))
            }
            _ => return Err(fail(format!("Unknown option: {}", arg.to_string_lossy()))),
        }
        Ok(())
    }
    fn resolve(self) -> Result<Options> {
        let Self {
            launcher,
            sway,
            pointer,
            output,
            effects,
            inside,
            revision,
            parent_net,
            egl,
        } = self;
        let output = output.ok_or("--output required")?;
        let output = if output.is_absolute() {
            output
        } else {
            env::current_dir()?.join(output)
        };
        Ok(Options {
            launcher: immutable_path(&launcher.ok_or("--launcher required")?, "launcher")?,
            sway: immutable_path(&sway.ok_or("--sway required")?, "compositor")?,
            pointer: immutable_path(&pointer.ok_or("--pointer-tool required")?, "pointer")?,
            output,
            effects,
            inside,
            revision,
            parent_net,
            egl: egl
                .map(|path| immutable_path(&path, "EGL vendor"))
                .transpose()?,
        })
    }
}
