use super::*;

#[derive(Default)]
struct Arguments {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    atspi: Option<PathBuf>,
    output: Option<PathBuf>,
    source: PathBuf,
    egl: Option<PathBuf>,
    effects: bool,
    inside: bool,
    parent_net: Option<String>,
    revision: Option<String>,
}
impl Arguments {
    fn apply(
        &mut self,
        x: std::ffi::OsString,
        a: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match x.to_str() {
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(a.next().ok_or("launcher value")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(a.next().ok_or("sway value")?)),
            Some("--pointer-tool") => {
                self.pointer = Some(PathBuf::from(a.next().ok_or("pointer value")?))
            }
            Some("--at-spi-prefix") => {
                self.atspi = Some(PathBuf::from(a.next().ok_or("atspi value")?))
            }
            Some("--output") => self.output = Some(PathBuf::from(a.next().ok_or("output value")?)),
            Some("--source") => self.source = PathBuf::from(a.next().ok_or("source value")?),
            _ => self.switch(x, a)?,
        }
        Ok(())
    }
    fn switch(
        &mut self,
        x: std::ffi::OsString,
        a: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match x.to_str() {
            Some("--egl-vendor") => self.egl = Some(PathBuf::from(a.next().ok_or("egl value")?)),
            Some("--parent-net") => {
                self.parent_net = Some(a.next().ok_or("net value")?.to_string_lossy().into_owned())
            }
            Some("--source-revision") => {
                self.revision = Some(
                    a.next()
                        .ok_or("revision value")?
                        .to_string_lossy()
                        .into_owned(),
                )
            }
            Some("--effects") => self.effects = true,
            Some("--inside") => self.inside = true,
            _ => {
                return Err(fail(format!(
                    "Unknown clock option: {}",
                    x.to_string_lossy()
                )));
            }
        }
        Ok(())
    }
}

impl Opt {
    pub(super) fn parse() -> Result<Self> {
        let mut flags = Arguments {
            source: env::current_dir()?,
            egl: env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").map(PathBuf::from),
            ..Arguments::default()
        };

        let mut a = env::args_os().skip(1);
        while let Some(x) = a.next() {
            flags.apply(x, &mut a)?;
        }
        let Arguments {
            launcher,
            sway,
            pointer,
            atspi,
            output,
            source,
            egl,
            effects,
            inside,
            parent_net,
            revision,
        } = flags;
        Ok(Self {
            launcher: launcher.ok_or("launcher required")?,
            sway: sway.ok_or("sway required")?,
            pointer: pointer.ok_or("pointer required")?,
            atspi: atspi.ok_or("atspi required")?,
            output: output.unwrap_or_else(|| PathBuf::from("/artifacts")),
            source,
            egl,
            effects,
            inside,
            parent_net,
            revision,
        })
    }
}
