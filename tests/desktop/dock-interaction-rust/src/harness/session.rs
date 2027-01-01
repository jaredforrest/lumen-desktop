use super::*;
#[derive(Default)]
struct Parsed {
    scenario: String,
    output: Option<PathBuf>,
    source: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
impl Options {
    pub fn parse() -> Result<Self> {
        let mut args = env::args_os().skip(1);
        let scenario = args
            .next()
            .ok_or("Missing Dock scenario")?
            .to_string_lossy()
            .into_owned();
        Self::arguments(scenario, args)
    }
    fn arguments(
        scenario: String,
        mut args: impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<Self> {
        let mut parsed = Parsed {
            scenario,
            ..Parsed::default()
        };
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--output") => {
                    parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
                }
                Some("--source") => {
                    parsed.source = Some(PathBuf::from(args.next().ok_or("Missing source")?))
                }
                Some("--launcher") => {
                    parsed.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
                }
                Some("--sway") => {
                    parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?))
                }
                Some("--pointer-tool") => {
                    parsed.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
                }
                Some("--effects") => parsed.effects = true,
                Some("--inside") => parsed.inside = true,
                _ => return Err(fail("Unknown Dock fixture option")),
            }
        }
        Self::resolve(parsed)
    }
    fn resolve(parsed: Parsed) -> Result<Self> {
        let Parsed {
            scenario,
            output,
            source,
            launcher,
            sway,
            pointer,
            effects,
            inside,
        } = parsed;
        Ok(Self {
            scenario,
            output: env::current_dir()?.join(output.ok_or("--output required")?),
            source: source.unwrap_or(env::current_dir()?).canonicalize()?,
            launcher: launcher.ok_or("--launcher required")?.canonicalize()?,
            sway: sway.ok_or("--sway required")?.canonicalize()?,
            pointer: pointer.ok_or("--pointer-tool required")?.canonicalize()?,
            effects,
            inside,
        })
    }
}
pub fn private_session() -> Result<()> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let root = PathBuf::from(format!("/tmp/ldi-{}-{nanos}", std::process::id()));
    fs::create_dir(&root)?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    let mut command = Command::new("dbus-run-session");
    command
        .arg("--")
        .arg(env::current_exe()?)
        .args(env::args_os().skip(1))
        .arg("--inside")
        .env("HOME", &root)
        .env("XDG_RUNTIME_DIR", &root);
    for name in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        command.env_remove(name);
    }
    let status = command.status();
    let _ = fs::remove_dir_all(&root);
    require(status?.success(), "Private Dock fixture failed")
}
