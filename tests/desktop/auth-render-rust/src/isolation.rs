use super::*;

pub(super) fn output(options: &Options) -> Result<PathBuf> {
    let out = fs::canonicalize(
        options
            .output
            .as_ref()
            .unwrap()
            .parent()
            .unwrap_or(Path::new(".")),
    )?
    .join(
        options
            .output
            .as_ref()
            .unwrap()
            .file_name()
            .ok_or("Output needs a name")?,
    );
    require(!out.exists(), "Fresh output directory required")?;
    fs::create_dir_all(&out)?;
    Ok(out)
}

pub(super) fn session(options: &Options) -> Result<(TempDir, PathBuf)> {
    let runtime = TempDir::with_prefix("auth-qa-")?;
    fs::set_permissions(runtime.path(), fs::Permissions::from_mode(0o700))?;
    let bus_config = runtime.path().join("bus.conf");
    fs::write(
        &bus_config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen>{}<policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            runtime.path().display(),
            if options.greeter_startup {
                let services = fs::canonicalize(env::var("LUMEN_TEST_A11Y_SERVICES")?)?;
                require(
                    !path(&services)
                        .chars()
                        .any(|c| matches!(c, '<' | '>' | '&' | '"' | '\'')),
                    "Unsafe service directory",
                )?;
                format!("<servicedir>{}</servicedir>", services.display())
            } else {
                String::new()
            }
        ),
    )?;
    Ok((runtime, bus_config))
}

pub(super) fn command(
    options: &Options,
    out: &std::path::Path,
    runtime: &TempDir,
    bus_config: &std::path::Path,
) -> Result<Command> {
    let mut command = Command::new("dbus-run-session");
    command
        .arg(format!("--config-file={}", bus_config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    command
        .arg("--inside")
        .arg("--source")
        .arg(fs::canonicalize(options.source.as_ref().unwrap())?)
        .arg("--launcher")
        .arg(fs::canonicalize(options.launcher.as_ref().unwrap())?)
        .arg("--sway")
        .arg(fs::canonicalize(options.sway.as_ref().unwrap())?)
        .arg("--output")
        .arg(out);
    command
        .env("HOME", runtime.path())
        .env("XDG_RUNTIME_DIR", runtime.path());
    if options.startup_timing {
        command.arg("--startup-timing");
    }
    if options.greeter_startup {
        command.arg("--greeter-startup");
    }
    if options.system_sway_fonts {
        command.arg("--system-sway-fonts");
    }
    if let Some(value) = &options.quickshell {
        command.arg("--quickshell").arg(fs::canonicalize(value)?);
    }
    Ok(command)
}

pub(super) fn configure(
    options: &Options,
    out: &std::path::Path,
    runtime: &TempDir,
    command: &mut Command,
) -> Result<()> {
    for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
        command.env(format!("XDG_{key}_HOME"), out.join(key.to_lowercase()));
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        command.env_remove(key);
    }
    command.env(
        "DBUS_SYSTEM_BUS_ADDRESS",
        format!("unix:path={}/no-system-bus", runtime.path().display()),
    );
    command
        .env("QT_ACCESSIBILITY", "0")
        .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0")
        .env("NO_AT_BRIDGE", "1")
        .env("GTK_A11Y", "none");
    if let Some(value) = &options.assets {
        command.arg("--assets").arg(fs::canonicalize(value)?);
    }
    if let Some(value) = &options.font_config {
        command.arg("--font-config").arg(fs::canonicalize(value)?);
    }
    if let Some(value) = &options.lock_wrapper {
        command.arg("--lock-wrapper").arg(fs::canonicalize(value)?);
    }
    Ok(())
}

pub(super) fn outer(options: &Options) -> Result<()> {
    let out = output(options)?;
    let (runtime, bus_config) = session(options)?;
    let mut command = command(options, &out, &runtime, &bus_config)?;
    configure(options, &out, &runtime, &mut command)?;
    let status = command.status()?;
    require(
        status.success(),
        format!("Private auth test exited {status}"),
    )
}
