use super::*;
impl Opt {
    pub(super) fn parse() -> Result<Self> {
        let mut assets = None;
        let mut output = None;
        let mut launcher = None;
        let mut sway = PathBuf::from("sway");
        let mut inside = false;
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--assets") => {
                    assets = Some(PathBuf::from(args.next().ok_or("--assets value")?))
                }
                Some("--output") => {
                    output = Some(PathBuf::from(args.next().ok_or("--output value")?))
                }
                Some("--launcher") => {
                    launcher = Some(PathBuf::from(args.next().ok_or("--launcher value")?))
                }
                Some("--sway") => sway = PathBuf::from(args.next().ok_or("--sway value")?),
                Some("--inside") => inside = true,
                _ => return Err(error(format!("unknown option: {}", arg.to_string_lossy()))),
            }
        }
        Self::paths(assets, output, launcher, sway, inside)
    }
    fn paths(
        assets: Option<PathBuf>,
        output: Option<PathBuf>,
        launcher: Option<PathBuf>,
        sway: PathBuf,
        inside: bool,
    ) -> Result<Self> {
        let cwd = env::current_dir()?;
        let absolute = |p: PathBuf| if p.is_absolute() { p } else { cwd.join(p) };
        Ok(Self {
            assets: absolute(assets.ok_or("--assets required")?).canonicalize()?,
            output: absolute(output.ok_or("--output required")?),
            launcher: absolute(launcher.ok_or("--launcher required")?).canonicalize()?,
            sway: if sway == Path::new("sway") {
                sway
            } else {
                absolute(sway)
            },
            inside,
        })
    }
}
