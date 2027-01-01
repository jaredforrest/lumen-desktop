use super::*;
pub(super) fn private_entry(opt: &Opt) -> Result<()> {
    fs::create_dir(&opt.output)?;
    let runtime = env::temp_dir().join(format!("lumen-icons-{}-{}", std::process::id(), number()?));
    fs::create_dir(&runtime)?;
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
    let result = enter(opt, &runtime);
    let _ = fs::remove_dir_all(&runtime);
    result
}
fn enter(opt: &Opt, runtime: &Path) -> Result<()> {
    let config = opt.output.join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth><policy \
                context=\"default\"><allow own=\"*\"/><allow send_destination=\"*\"/><allow \
                receive_sender=\"*\"/></policy></busconfig>",
            runtime.display()
        ),
    )?;
    write_json(
        &opt.output.join("bootstrap.json"),
        &json!({"privateHome":true,"privateXdg":true,"ambientSessionRemoved":true,"activationDirectories":false,
                "systemBus":"inert","scope":"Disposable nested session only"}),
    )?;
    let mut child = Command::new("dbus-run-session");
    child
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .args(env::args_os().skip(1))
        .arg("--inside");
    child
        .env("HOME", runtime.join("home"))
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("QT_ACCESSIBILITY", "0")
        .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0")
        .env("NO_AT_BRIDGE", "1")
        .env("GTK_A11Y", "none");
    child
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/no-system-bus", runtime.display()),
        )
        .env(
            "PULSE_SERVER",
            format!("unix:{}/no-pulse", runtime.display()),
        )
        .env("PIPEWIRE_REMOTE", "no-pipewire");
    fs::create_dir(runtime.join("home"))?;
    for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
        let dir = runtime.join(key.to_lowercase());
        fs::create_dir(&dir)?;
        child.env(format!("XDG_{key}_HOME"), dir);
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        child.env_remove(key);
    }
    require(child.status()?.success(), "private icon fixture failed")
}
pub(super) fn fake_bus() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let config = args
        .iter()
        .find_map(|v| v.strip_prefix("--config-file="))
        .ok_or("config file")?;
    let keys = [
        "HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "DBUS_SYSTEM_BUS_ADDRESS",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ];
    let mut values = serde_json::Map::new();
    for key in keys {
        values.insert(
            key.into(),
            env::var(key).ok().map_or(Value::Null, Value::String),
        );
    }
    write_json(
        Path::new(&env::var("ICON_BOOTSTRAP_CAPTURE")?),
        &json!({"args":args,"configuration":text(Path::new(config))?,"environment":values}),
    )
}
pub(super) fn fake_calendar() -> Result<()> {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    let request: Value = serde_json::from_str(&line)?;
    require(
        request["action"] == "list" || request["action"] == "load",
        "unexpected calendar request",
    )?;
    println!(
        "{}",
        json!({"configured":false,"events":[],"monthEvents":[],"days":[],"providers":[],"total":0})
    );
    Ok(())
}
