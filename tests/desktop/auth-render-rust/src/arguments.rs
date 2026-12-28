use super::*;

impl Options {
    fn apply(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--source") => {
                self.source = Some(PathBuf::from(args.next().ok_or("Missing --source")?))
            }
            Some("--assets") => {
                self.assets = Some(PathBuf::from(args.next().ok_or("Missing --assets")?))
            }
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing --launcher")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing --sway")?)),
            Some("--font-config") => {
                self.font_config = Some(PathBuf::from(args.next().ok_or("Missing --font-config")?))
            }
            Some("--lock-wrapper") => {
                self.lock_wrapper =
                    Some(PathBuf::from(args.next().ok_or("Missing --lock-wrapper")?))
            }
            _ => self.setting(arg, args)?,
        }
        Ok(())
    }
    fn setting(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing --output")?))
            }
            Some("--inside") => self.inside = true,
            Some("--startup-timing") => self.startup_timing = true,
            Some("--greeter-startup") => self.greeter_startup = true,
            Some("--system-sway-fonts") => self.system_sway_fonts = true,
            Some("--quickshell") => {
                self.quickshell = Some(PathBuf::from(args.next().ok_or("Missing --quickshell")?))
            }
            _ => return Err(fail(format!("Unknown option: {}", arg.to_string_lossy()))),
        }
        Ok(())
    }
}

impl Options {
    pub(super) fn parse() -> Result<Self> {
        let mut options = Self::default();
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            options.apply(arg, &mut args)?;
        }
        require(
            options.source.is_some()
                && options.output.is_some()
                && options.launcher.is_some()
                && options.sway.is_some(),
            "--source, --output, --launcher and --sway required",
        )?;
        if options.greeter_startup {
            require(
                options.assets.is_some()
                    && options.font_config.is_some()
                    && options.quickshell.is_some(),
                "Startup probe requires --assets, --font-config and --quickshell",
            )?;
        } else {
            require(
                !options.system_sway_fonts && options.quickshell.is_none(),
                "Runtime/font controls require --greeter-startup",
            )?;
        }
        Ok(options)
    }
}
