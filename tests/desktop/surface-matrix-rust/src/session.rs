use super::*;
#[derive(Default)]
struct Parsed {
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: PathBuf,
    source: PathBuf,
    theme: Option<String>,
    native_frame: String,
    inside: bool,
}
impl Options {
    pub(super) fn parse() -> Result<Self> {
        let source = env::current_dir()?.join("res/lumen-desktop");
        Self::arguments(source)
    }
    fn arguments(source: PathBuf) -> Result<Self> {
        let mut parsed = Parsed {
            source,
            sway: PathBuf::from("sway"),
            native_frame: "off".to_owned(),
            ..Parsed::default()
        };
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--output") => {
                    parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
                }
                Some("--launcher") => {
                    parsed.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
                }
                Some("--sway") => parsed.sway = PathBuf::from(args.next().ok_or("Missing sway")?),
                Some("--source") => {
                    parsed.source = PathBuf::from(args.next().ok_or("Missing source")?)
                }
                Some("--theme") => {
                    parsed.theme = Some(
                        args.next()
                            .ok_or("Missing theme")?
                            .to_string_lossy()
                            .into_owned(),
                    )
                }
                Some("--native-frame") => {
                    parsed.native_frame = args
                        .next()
                        .ok_or("Missing native frame")?
                        .to_string_lossy()
                        .into_owned()
                }
                Some("--inside") => parsed.inside = true,
                _ => {
                    return Err(fail(format!(
                        "Unknown surface matrix option: {}",
                        arg.to_string_lossy()
                    )));
                }
            }
        }
        Self::resolve(parsed)
    }
    fn resolve(parsed: Parsed) -> Result<Self> {
        let Parsed {
            output,
            launcher,
            sway,
            source,
            theme,
            native_frame,
            inside,
        } = parsed;
        let theme = theme.ok_or("--theme required")?;
        require(
            theme == "dark" || theme == "light",
            "Theme must be dark or light",
        )?;
        require(
            native_frame == "on" || native_frame == "off",
            "Native frame must be on or off",
        )?;
        let output = output.ok_or("--output required")?;
        Ok(Self {
            output: if output.is_absolute() {
                output
            } else {
                env::current_dir()?.join(output)
            },
            launcher: launcher.ok_or("--launcher required")?,
            sway,
            source,
            theme,
            native_frame,
            inside,
        })
    }
}
fn command_env(root: &Path) -> BTreeMap<String, String> {
    let mut env = env::vars().collect::<BTreeMap<_, _>>();
    env.insert("HOME".into(), path_string(root));
    env.insert("XDG_RUNTIME_DIR".into(), path_string(root));
    env.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", root.display()),
    );
    for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
        env.insert(
            format!("XDG_{key}_HOME"),
            path_string(&root.join(key.to_lowercase())),
        );
    }
    for key in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        env.remove(key);
    }
    for (key, value) in [
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        env.insert(key.into(), value.into());
    }
    env
}
pub(super) fn outer(options: &Options) -> Result<()> {
    let root = tempfile::Builder::new()
        .prefix("lumen-surfaces-")
        .tempdir()?;
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700))?;
    let mut env = command_env(root.path());
    env.remove("DBUS_SESSION_BUS_ADDRESS");
    let bus_config = root.path().join("bus.conf");
    fs::write(
        &bus_config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth><policy \
                context=\"default\"><allow own=\"*\"/><allow send_destination=\"*\"/><allow \
                receive_sender=\"*\"/></policy></busconfig>",
            root.path().display()
        ),
    )?;
    let mut launch = Command::new("dbus-run-session");
    launch
        .arg(format!("--config-file={}", bus_config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    launch
        .arg("--inside")
        .arg("--output")
        .arg(&options.output)
        .arg("--launcher")
        .arg(&options.launcher)
        .arg("--sway")
        .arg(&options.sway);
    launch
        .arg("--source")
        .arg(&options.source)
        .arg("--theme")
        .arg(&options.theme)
        .arg("--native-frame")
        .arg(&options.native_frame)
        .env_clear()
        .envs(env);
    let status = launch.status()?;
    require(
        status.success(),
        format!("Surface matrix private session exited {status}"),
    )
}
use std::os::unix::fs::PermissionsExt;
