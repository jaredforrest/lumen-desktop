use super::*;

fn fixture_uid() -> libc::uid_t {
    // SAFETY: getuid reads the real user ID of this process by value.
    unsafe { libc::getuid() }
}

fn check_boundary() -> Result<()> {
    require(
        fixture_uid() != 0,
        "Private fixture must not run as root",
    )?;
    require(
        env::var("HOME")? == "/home/fixture",
        "Full private home required",
    )?;
    let homes = fs::read_dir("/home")?
        .filter_map(|row| row.ok().map(|row| row.file_name()))
        .collect::<Vec<_>>();
    require(
        homes == [OsStr::new("fixture")],
        "Only fixture home may be visible",
    )?;
    require(!Path::new("/.old-root").exists(), "Host root is visible")?;
    let network = fs::read_to_string("/proc/net/dev")?;
    let interfaces = network
        .lines()
        .skip(2)
        .filter_map(|line| line.split_once(':').map(|(name, _)| name.trim().to_owned()))
        .collect::<Vec<_>>();
    require(interfaces == ["lo"], "Private loopback network required")?;
    require(
        !Path::new("/dev/pts/ptmx").exists(),
        "Private PTY was exposed",
    )?;
    for name in ["dri", "snd", "video0", "udmabuf"] {
        require(
            !Path::new("/dev").join(name).exists(),
            &format!("Hardware device visible: /dev/{name}"),
        )?;
    }
    Ok(())
}

pub fn private_environment() -> Result<BTreeMap<String, String>> {
    check_boundary()?;

    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for (key, value) in [
        ("QT_QPA_PLATFORM", "offscreen"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        ("LUMEN_NEARBY_SHARING_LABEL", "Nearby Sharing"),
        ("LUMEN_NEARBY_SHARING_PROVIDER", ""),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
    ] {
        values.insert(key.into(), value.into());
    }
    for key in [
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    Ok(values)
}
pub fn inner(options: &Options) -> Result<()> {
    inner_with_timeout(options, 35)
}
pub fn inner_with_timeout(options: &Options, seconds: u64) -> Result<()> {
    let private = private_environment()?;
    let mut command = Command::new("timeout");
    command
        .arg(format!("{}s", seconds.clamp(1, 60)))
        .arg("dbus-run-session");
    let config = options.output.join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir=/run/fixture</listen><policy user=\"{}\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            fixture_uid()
        ),
    )?;
    command
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .args(command_args(options, true))
        .env_clear()
        .envs(private);
    let status = command.status()?;
    require(
        status.success(),
        &format!("Private D-Bus share menu fixture exited {status}"),
    )
}
