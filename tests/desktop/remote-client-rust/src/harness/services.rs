use super::*;
fn owned(bus: &Connection, name: &str) -> Result<bool> {
    Ok(Proxy::new(
        bus,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )?
    .call("NameHasOwner", &(name,))?)
}
pub(super) fn run(f: &mut Harness, random: [u8; 256]) -> Result<()> {
    let config = PathBuf::from(f.env.get("XDG_CONFIG_HOME").ok_or("Private config")?);
    audio(f, &config, random)?;
    keyring(f)?;
    accessibility(f)?;
    configure(f, &config)?;
    compositor(f)?;
    f.keyboard = Some(PhysicalKeyboard::start(
        &f.o.tool("keyboard"),
        &f.env,
        &f.out.join("keyboard.log"),
    )?);
    crate::protocols::target(f)?;
    crate::protocols::run(f)
}
fn audio(f: &mut Harness, config: &Path, random: [u8; 256]) -> Result<()> {
    let cookie = config.join("pulse/cookie");
    fs::create_dir_all(cookie.parent().ok_or("Cookie parent")?)?;
    fs::write(&cookie, random)?;
    fs::set_permissions(&cookie, fs::Permissions::from_mode(0o600))?;
    let audio = lumen_application_isolation::audio::start_null_sink(
        &f.o.tool("audio"),
        &mut f.env,
        &f.out,
    )?;
    f.children.push(audio);
    Ok(())
}
fn keyring(f: &mut Harness) -> Result<()> {
    let log = File::create(f.out.join("keyring.log"))?;
    let mut command = f.command(f.o.tool("keyring").join("bin/gnome-keyring-daemon"));
    command
        .args(["--foreground", "--components=secrets", "--unlock"])
        .stdin(Stdio::piped())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log));
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut keyring = command.spawn()?;
    keyring
        .stdin
        .take()
        .ok_or("Keyring input")?
        .write_all(f.password.as_bytes())?;
    f.children.push(keyring);
    wait("private secret service", || {
        Ok(owned(&f.bus, "org.freedesktop.secrets")?.then_some(()))
    })?;
    Ok(())
}
fn accessibility(f: &mut Harness) -> Result<()> {
    f.launch_s(
        f.o.tool("at-spi-prefix")
            .join("libexec/at-spi-bus-launcher"),
        &["--launch-immediately"],
        "a11y-bus.log",
    )?;
    wait("private accessibility bus", || {
        Ok(owned(&f.bus, "org.a11y.Bus")?.then_some(()))
    })?;
    Proxy::new(&f.bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status")?
        .set_property("IsEnabled", true)?;
    let accessibility_address: String =
        Proxy::new(&f.bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")?
            .call("GetAddress", &())?;
    f.env
        .insert("AT_SPI_BUS_ADDRESS".into(), accessibility_address.clone());
    f.launch_s(
        f.o.tool("at-spi-prefix").join("libexec/at-spi2-registryd"),
        &[],
        "a11y-registry.log",
    )?;
    f.observer = Some(BusProvider::connect(&accessibility_address)?);
    Ok(())
}
fn configure(f: &mut Harness, config: &Path) -> Result<()> {
    for (directory, name, body) in [
        (
            "remmina",
            "remmina.pref",
            if f.o.legacy_clipboard_workflow() {
                "[remmina_pref]\nfloating_toolbar_monitor=0\ndisable_tray_icon=true\nconfirm_close=false\n"
            } else if f.o.viewer_workflow() {
                "[remmina_pref]\nfloating_toolbar_monitor=0\ndisable_tray_icon=true\nhostkey=65481\nshortcutkey_fullscreen=102\n"
            } else {
                "[remmina_pref]\nfloating_toolbar_monitor=0\ndisable_tray_icon=true\n"
            },
        ),
        (
            "gtk-3.0",
            "settings.ini",
            "[Settings]\ngtk-font-name=DejaVu Sans 10\ngtk-icon-theme-name=Adwaita\n",
        ),
    ] {
        fs::create_dir_all(config.join(directory))?;
        fs::write(config.join(directory).join(name), body)?;
    }
    let dispatch_dir = f.private.join("dispatch");
    fs::create_dir(&dispatch_dir)?;
    symlink(env::current_exe()?, dispatch_dir.join("remmina"))?;
    f.env.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            dispatch_dir.display(),
            f.env.get("PATH").ok_or("Pinned PATH")?
        ),
    );
    f.env.insert(
        "LUMEN_REMOTE_TEST_CLIENT".into(),
        s(&f.o.tool("remmina").join("bin/remmina")),
    );
    Ok(())
}
fn compositor(f: &mut Harness) -> Result<()> {
    let compositor_config = f.out.join("sway.conf");
    fs::write(
        &compositor_config,
        "output HEADLESS-1 resolution 1920x1080 position 0 0\noutput HEADLESS-2 resolution 1280x720 position 1920 \
            0\nseat seat0 fallback true\nseat remote fallback false\nxwayland disable\nfocus_follows_mouse \
            no\nfor_window [app_id=\"org.lumen.RemoteTarget\"] move to output HEADLESS-2, fullscreen \
            enable\nfor_window [app_id=\"org.remmina.Remmina\"] floating enable, resize set 1100 700, move to output \
            HEADLESS-1\n",
    )?;
    f.launch_s(
        f.o.tool("sway"),
        &["--unsupported-gpu", "-c", &s(&compositor_config)],
        "sway.log",
    )?;
    let runtime = PathBuf::from(f.env.get("XDG_RUNTIME_DIR").ok_or("Runtime")?);
    let socket = wait("compositor", || {
        Ok(fs::read_dir(&runtime)?
            .flatten()
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("sway-ipc"))
            }))
    })?;
    f.env.insert("SWAYSOCK".into(), s(&socket));
    let display = wait("Wayland display", || {
        Ok(fs::read_dir(&runtime)?
            .flatten()
            .map(|entry| entry.file_name())
            .find(|name| {
                name.to_string_lossy().starts_with("wayland-")
                    && !name.to_string_lossy().ends_with(".lock")
            }))
    })?;
    f.env.insert(
        "WAYLAND_DISPLAY".into(),
        display.to_string_lossy().into_owned(),
    );
    Ok(())
}
