use super::*;
fn private_environment(root: &Path) -> BTreeMap<String, String> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    values.insert("HOME".into(), root.display().to_string());
    values.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    for name in ["CONFIG", "STATE", "CACHE", "DATA"] {
        values.insert(
            format!("XDG_{name}_HOME"),
            root.join(name.to_lowercase()).display().to_string(),
        );
    }
    for name in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(name);
    }
    values.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", root.display()),
    );
    values
}
pub(super) fn outer(options: &Options) -> Result<()> {
    let private = tempfile::tempdir()?;
    let config = private.path().join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            private.path().display()
        ),
    )?;
    let mut command = Command::new("timeout");
    command
        .arg("90s")
        .arg("dbus-run-session")
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .arg("--inside");
    command
        .arg("--launcher")
        .arg(&options.launcher)
        .arg("--fixtures")
        .arg(&options.fixtures)
        .arg("--sway")
        .arg(&options.sway)
        .arg("--keyboard")
        .arg(&options.keyboard);
    command
        .arg("--output")
        .arg(&options.output)
        .env_clear()
        .envs(private_environment(private.path()));
    if options.effects {
        command.arg("--effects");
    }
    if let Some(path) = &options.fontconfig {
        command.arg("--font-config").arg(path);
    }
    if let Some(path) = &options.software_driver {
        command.arg("--software-driver").arg(path);
    }
    if let Some(revision) = &options.source_revision {
        command.arg("--source-revision").arg(revision);
    }
    let status = command.status()?;
    require(
        status.success(),
        &format!("Private shortcut fixture exited {status}"),
    )
}
