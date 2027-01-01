use super::*;

pub(super) fn outer(options: &Options) -> Result<()> {
    ensure(
        !options.output.exists(),
        format!("Fresh output required: {}", options.output.display()),
    )?;
    fs::create_dir_all(&options.output)?;
    let runtime = tempfile::Builder::new().prefix("sway-frame-").tempdir()?;
    fs::set_permissions(runtime.path(), fs::Permissions::from_mode(0o700))?;
    let config = options.output.join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            runtime.path().display()
        ),
    )?;
    let mut cmd = Command::new("dbus-run-session");
    cmd.arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .arg("--inside");
    cmd.arg("--sway")
        .arg(&options.sway)
        .arg("--output")
        .arg(&options.output)
        .arg("--pointer-tool")
        .arg(&options.pointer)
        .arg("--assets")
        .arg(&options.assets);
    if let Some(launcher) = &options.launcher {
        cmd.arg("--launcher").arg(launcher);
    }
    if options.core_only {
        cmd.arg("--core-only");
    }
    if options.effects {
        cmd.arg("--effects");
    }
    cmd.env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env_remove("AT_SPI_BUS_ADDRESS")
        .env("XDG_RUNTIME_DIR", runtime.path());
    for (key, value) in [
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        cmd.env(key, value);
    }
    let status = cmd.status()?;
    ensure(
        status.success(),
        format!("Private window frame fixture exited {status}"),
    )
}
