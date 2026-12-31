use super::*;

pub(super) fn command(opt: &Opt, bus: &std::path::Path) -> Result<Command> {
    let mut cmd = if opt.mode == "screen-reader-input" {
        let mut command = Command::new(opt.extra("--isolation-tool")?);
        command.args([
            "--user",
            "--map-current-user",
            "--pid",
            "--fork",
            "--mount-proc",
            "--kill-child",
            "--net",
            "dbus-run-session",
        ]);
        command
    } else {
        Command::new("dbus-run-session")
    };
    cmd.arg(format!("--config-file={}", bus.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .args(opt.args());
    Ok(cmd)
}

pub(super) fn environment(root: &Path) -> Result<BTreeMap<String, String>> {
    let mut environment = env::vars().collect::<BTreeMap<_, _>>();
    environment.insert("HOME".into(), root.display().to_string());
    environment.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    environment.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/absent-system", root.display()),
    );
    for key in ["CONFIG", "STATE", "DATA", "CACHE"] {
        let value = root.join(key.to_lowercase());
        fs::create_dir_all(&value)?;
        environment.insert(format!("XDG_{key}_HOME"), value.display().to_string());
    }
    for key in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "AT_SPI_BUS_ADDRESS",
        "NO_AT_BRIDGE",
        "GTK_A11Y",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        environment.remove(key);
    }
    Ok(environment)
}

pub(super) fn outer(opt: Opt) -> Result<i32> {
    let live = Path::new(&format!("/run/user/{}/at-spi/bus_0", unsafe {
        libc::getuid()
    }))
    .to_path_buf();
    let live_before = fs::metadata(&live)
        .ok()
        .map(|value| std::os::unix::fs::MetadataExt::ino(&value));
    fs::create_dir(&opt.output)?;
    let private = tempfile::tempdir()?;
    let root = private.path();
    let bus = root.join("bus.conf");
    fs::write(
        &bus,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            root.display()
        ),
    )?;
    let mut cmd = command(&opt, &bus)?;
    let environment = environment(root)?;
    let status = cmd.env_clear().envs(environment).status()?;
    let live_after = fs::metadata(&live)
        .ok()
        .map(|value| std::os::unix::fs::MetadataExt::ino(&value));
    ensure(
        live_before == live_after,
        "Live accessibility socket changed",
    )?;
    Ok(status.code().unwrap_or(1))
}
