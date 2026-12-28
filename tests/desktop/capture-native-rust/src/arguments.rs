use super::*;

impl Options {
    fn apply(
        &mut self,
        name: &str,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match name {
            "--launcher" => self.launcher = PathBuf::from(args.next().ok_or("Missing launcher")?),
            "--sway" => self.sway = PathBuf::from(args.next().ok_or("Missing sway")?),
            "--pointer-tool" => self.pointer = PathBuf::from(args.next().ok_or("Missing pointer")?),
            "--pipewire" => self.pipewire = PathBuf::from(args.next().ok_or("Missing PipeWire")?),
            "--capture-shim" => {
                self.shim = PathBuf::from(args.next().ok_or("Missing capture shim")?)
            }
            "--at-spi-prefix" => self.atspi = PathBuf::from(args.next().ok_or("Missing AT-SPI")?),
            _ => self.setting(name, args)?,
        }
        Ok(())
    }
    fn setting(
        &mut self,
        name: &str,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match name {
            "--output" => self.output = PathBuf::from(args.next().ok_or("Missing output")?),
            "--source" => self.source = PathBuf::from(args.next().ok_or("Missing source")?),
            "--egl-vendor" => {
                self.egl = Some(PathBuf::from(args.next().ok_or("Missing EGL vendor")?))
            }
            "--effects" => self.effects = true,
            "--inside" => self.inside = true,
            "--parent-net" => {
                self.parent_net = Some(
                    args.next()
                        .ok_or("Missing parent network")?
                        .to_string_lossy()
                        .into_owned(),
                )
            }
            "--source-revision" => {
                self.source_revision = Some(
                    args.next()
                        .ok_or("Missing source revision")?
                        .to_string_lossy()
                        .into_owned(),
                )
            }
            _ => return Err(format!("Unknown capture fixture option {name}").into()),
        }
        Ok(())
    }
}

impl Options {
    pub(super) fn parse() -> Result<Self> {
        let mut result = Self::default();
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            let name = arg.to_string_lossy();
            result.apply(&name, &mut args)?;
        }
        for (name, path) in [
            ("launcher", &result.launcher),
            ("sway", &result.sway),
            ("pointer", &result.pointer),
            ("pipewire", &result.pipewire),
            ("capture shim", &result.shim),
            ("AT-SPI", &result.atspi),
            ("output", &result.output),
        ] {
            ensure(!path.as_os_str().is_empty(), format!("Missing {name}"))?;
        }
        if result.source.as_os_str().is_empty() {
            result.source = env::current_dir()?;
        }
        if result.egl.is_none() {
            result.egl = env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").map(PathBuf::from);
        }
        Ok(result)
    }
}
