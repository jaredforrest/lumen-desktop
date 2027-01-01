use super::*;
#[derive(Default)]
struct Parsed {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    assets: Option<PathBuf>,
    output: Option<PathBuf>,
    private: Option<PathBuf>,
}
pub(super) fn options() -> Result<Options> {
    let mut parsed = Parsed::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                parsed.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--keyboard") => {
                parsed.keyboard = Some(PathBuf::from(args.next().ok_or("Missing keyboard")?))
            }
            Some("--assets") => {
                parsed.assets = Some(PathBuf::from(args.next().ok_or("Missing assets")?))
            }
            Some("--output") => {
                parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--private") => {
                parsed.private = Some(PathBuf::from(args.next().ok_or("Missing private home")?))
            }
            _ => return Err(fail("Unknown paired picker fixture option")),
        }
    }
    resolve_options(parsed)
}
fn resolve_options(parsed: Parsed) -> Result<Options> {
    let Parsed {
        launcher,
        sway,
        keyboard,
        assets,
        output,
        private,
    } = parsed;
    Ok(Options {
        launcher: launcher.ok_or("--launcher required")?,
        sway: sway.ok_or("--sway required")?,
        keyboard: keyboard.unwrap_or_else(|| PathBuf::from("wtype")),
        assets: assets.ok_or("--assets required")?,
        output: output.ok_or("--output required")?,
        private,
    })
}
pub(super) fn outer(options: &Options) -> Result<()> {
    let (output, private, values, config) = prepare(options)?;
    let keyboard = if options.keyboard == Path::new("wtype") {
        program("wtype", &values)?
    } else {
        fs::canonicalize(&options.keyboard)?
    };
    let mut launch = Command::new(program("timeout", &values)?);
    launch
        .arg("90s")
        .arg(program("dbus-run-session", &values)?)
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    launch
        .arg("--launcher")
        .arg(fs::canonicalize(&options.launcher)?)
        .arg("--sway")
        .arg(fs::canonicalize(&options.sway)?)
        .arg("--keyboard")
        .arg(keyboard)
        .arg("--assets")
        .arg(fs::canonicalize(&options.assets)?);
    launch
        .arg("--output")
        .arg(output)
        .arg("--private")
        .arg(private.path())
        .env_clear()
        .envs(&values);
    let status = launch.status()?;
    require(
        status.success(),
        format!("Private paired picker exited {status}"),
    )
}
fn prepare(options: &Options) -> Result<(PathBuf, tempfile::TempDir, Environment, PathBuf)> {
    require(!options.output.exists(), "Fresh output directory required")?;
    fs::create_dir_all(&options.output)?;
    let output = fs::canonicalize(&options.output)?;
    let private = tempfile::Builder::new()
        .prefix("lumen-paired-picker-")
        .tempdir()?;
    fs::set_permissions(private.path(), fs::Permissions::from_mode(0o700))?;
    let values = environment(&options.launcher, private.path())?;
    for key in ["config", "state", "data", "cache"] {
        fs::create_dir(private.path().join(key))?;
    }
    let config = private.path().join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            private.path().display()
        ),
    )?;
    Ok((output, private, values, config))
}
