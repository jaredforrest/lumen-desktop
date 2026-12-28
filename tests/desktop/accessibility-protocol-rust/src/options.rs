use super::*;
impl Options {
    pub(super) fn parse() -> Result<Self> {
        let mut output = None;
        let mut launcher = None;
        let mut sway = PathBuf::from("sway");
        let mut atspi = env::var_os("LUMEN_TEST_AT_SPI").map(PathBuf::from);
        let mut quickshell = PathBuf::from("quickshell");
        let mut full_shell = false;
        let mut inside = false;
        let mut args = env::args_os().skip(1);
        while let Some(a) = args.next() {
            match a.to_str() {
                Some("--output") => {
                    output = Some(PathBuf::from(args.next().ok_or("--output value")?))
                }
                Some("--launcher") => {
                    launcher = Some(PathBuf::from(args.next().ok_or("--launcher value")?))
                }
                Some("--sway") => sway = PathBuf::from(args.next().ok_or("--sway value")?),
                Some("--at-spi-prefix") => {
                    atspi = Some(PathBuf::from(args.next().ok_or("--at-spi-prefix value")?))
                }
                Some("--quickshell") => {
                    quickshell = PathBuf::from(args.next().ok_or("--quickshell value")?)
                }
                Some("--full-shell") => full_shell = true,
                Some("--inside") => inside = true,
                _ => return Err(fail(format!("Unknown argument: {}", a.to_string_lossy()))),
            }
        }
        Self::from_args(
            output, launcher, sway, atspi, quickshell, full_shell, inside,
        )
    }
    fn from_args(
        output: Option<PathBuf>,
        launcher: Option<PathBuf>,
        sway: PathBuf,
        atspi: Option<PathBuf>,
        quickshell: PathBuf,
        full_shell: bool,
        inside: bool,
    ) -> Result<Self> {
        let output = output.ok_or("--output required")?;
        Ok(Self {
            output: if output.is_absolute() {
                output
            } else {
                env::current_dir()?.join(output)
            },
            launcher: launcher.ok_or("--launcher required")?,
            sway,
            atspi: atspi.ok_or("--at-spi-prefix or LUMEN_TEST_AT_SPI required")?,
            quickshell,
            full_shell,
            inside,
        })
    }
}
