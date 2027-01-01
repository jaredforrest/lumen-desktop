use super::*;
#[derive(Default)]
struct Parsed {
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
pub(super) fn options() -> Result<Options> {
    let mut parsed = Parsed::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--output") => {
                parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--launcher") => {
                parsed.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--pointer-tool") => {
                parsed.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
            }
            Some("--effects") => parsed.effects = true,
            Some("--inside") => parsed.inside = true,
            _ => return Err(fail("Unknown Trash fixture option")),
        }
    }
    resolve_options(parsed)
}
fn resolve_options(parsed: Parsed) -> Result<Options> {
    let Parsed {
        output,
        launcher,
        sway,
        pointer,
        effects,
        inside,
    } = parsed;
    Ok(Options {
        output: output.ok_or("--output required")?,
        launcher: launcher.ok_or("--launcher required")?,
        sway: sway.ok_or("--sway required")?,
        pointer: pointer.ok_or("--pointer-tool required")?,
        effects,
        inside,
    })
}
fn private_environment(root: &Path) -> BTreeMap<String, String> {
    let excluded = [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ];
    let mut values = env::vars()
        .filter(|(key, _)| !excluded.contains(&key.as_str()))
        .collect::<BTreeMap<_, _>>();
    for key in ["HOME", "XDG_RUNTIME_DIR"] {
        values.insert(key.to_owned(), root.display().to_string());
    }
    for name in ["CONFIG", "STATE", "CACHE", "DATA"] {
        let folder = root.join(name.to_lowercase());
        values.insert(format!("XDG_{name}_HOME"), folder.display().to_string());
    }
    values
}
pub(super) fn outer(options: &Options) -> Result<()> {
    let private = tempfile::tempdir()?;
    let config = private.path().join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy user=\"{}\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            private.path().display(),
            unsafe { libc::getuid() }
        ),
    )?;
    let mut command = Command::new("timeout");
    command
        .arg("120s")
        .arg("dbus-run-session")
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    command
        .arg("--inside")
        .arg("--output")
        .arg(&options.output)
        .arg("--launcher")
        .arg(&options.launcher)
        .arg("--sway")
        .arg(&options.sway);
    command
        .arg("--pointer-tool")
        .arg(&options.pointer)
        .env_clear()
        .envs(private_environment(private.path()));
    if options.effects {
        command.arg("--effects");
    }
    let status = command.status()?;
    require(
        status.success(),
        &format!("Private Trash fixture exited {status}"),
    )
}
