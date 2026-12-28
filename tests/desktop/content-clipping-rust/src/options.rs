use super::*;
#[derive(Default)]
struct Paths {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    output: Option<PathBuf>,
    source: Option<PathBuf>,
    pointer: Option<PathBuf>,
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
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--source") => {
                self.source = Some(PathBuf::from(args.next().ok_or("Missing source")?))
            }
            Some("--pointer-tool") => {
                self.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
            }
            _ => {
                return Err(fail(format!(
                    "Unknown clipping option: {}",
                    arg.to_string_lossy()
                )));
            }
        }
        Ok(())
    }
}
impl Options {
    pub(super) fn parse() -> Result<Self> {
        let mut paths = Paths::default();
        let mut effects = false;
        let mut native_frame = None;
        let mut backend = None;
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--effects") => effects = true,
                Some("--native-frame") => {
                    native_frame = Some(match args.next().ok_or("Missing native frame")?.to_str() {
                        Some("on") => true,
                        Some("off") => false,
                        _ => return Err(fail("Invalid native frame")),
                    })
                }
                Some("--content-backend") => {
                    backend = Some(
                        args.next()
                            .ok_or("Missing backend")?
                            .to_string_lossy()
                            .into_owned(),
                    )
                }
                _ => paths.apply(&arg, &mut args)?,
            }
        }
        Self::resolve(paths, effects, native_frame, backend)
    }
    fn resolve(
        paths: Paths,
        effects: bool,
        native_frame: Option<bool>,
        backend: Option<String>,
    ) -> Result<Self> {
        let Paths {
            launcher,
            sway,
            output,
            source,
            pointer,
        } = paths;
        let backend = backend.ok_or("--content-backend required")?;
        require(
            backend == "software" || backend == "opengl",
            "Invalid content backend",
        )?;
        let current = env::current_dir()?;
        let output = output.ok_or("--output required")?;
        let output = if output.is_absolute() {
            output
        } else {
            current.join(output)
        };
        Ok(Self {
            launcher: launcher.ok_or("--launcher required")?.canonicalize()?,
            sway: sway.ok_or("--sway required")?.canonicalize()?,
            output,
            source: source.unwrap_or(current).canonicalize()?,
            pointer: pointer.unwrap_or(PathBuf::from("wlrctl")),
            effects,
            native_frame: native_frame.ok_or("--native-frame required")?,
            backend,
        })
    }
}
