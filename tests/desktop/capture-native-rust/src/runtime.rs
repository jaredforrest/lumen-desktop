use super::*;

pub(super) fn check_sandbox(o: &Options) -> Result<()> {
    ensure(
        // SAFETY: This credential query takes no arguments and returns the user ID by value.
        unsafe { libc::geteuid() } != 0,
        "Capture boundary unexpectedly root",
    )?;
    ensure(
        !Path::new("/.old-root").exists(),
        "Host root remains attached",
    )?;
    ensure(
        Some(s(&fs::read_link("/proc/self/ns/net")?)) != o.parent_net,
        "Capture network namespace was not isolated",
    )?;
    ensure(
        fs::read_dir("/home")?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .collect::<Vec<_>>()
            == vec![PathBuf::from("/home/fixture")],
        "Capture boundary exposed another home",
    )?;
    for name in ["dri", "snd", "video0"] {
        ensure(
            !Path::new("/dev").join(name).exists(),
            format!("Hardware {name} visible"),
        )?;
    }
    ensure(
        Path::new("/dev/udmabuf").exists() == o.effects,
        "Software allocator boundary mismatch",
    )?;
    Ok(())
}

pub(super) fn check_renderer(o: &Options) -> Result<()> {
    if o.effects {
        let meta = fs::metadata("/dev/udmabuf")?;
        use std::os::unix::fs::{FileTypeExt, MetadataExt};
        ensure(
            meta.file_type().is_char_device(),
            "Software allocator is not a character device",
        )?;
        let device = meta.rdev();
        save(
            &o.output.join("software-device.json"),
            &json!({
                "device":"udmabuf","major":libc::major(device),"minor":libc::minor(device),
                "hardwarePathsAbsent":true,"renderer":"gles2","forceSoftware":true,
            }),
        )?;
    }
    Ok(())
}

pub(super) fn private_session(o: &Options) -> Result<Session> {
    let mut f = Session::existing(&o.output, &o.launcher, &o.sway, "lumen-capture-native-")?;
    f.set_many(&[
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "1"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if o.effects { "gles2" } else { "pixman" }),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("PIPEWIRE_REMOTE", "capture-fixture"),
    ]);
    f.set("PIPEWIRE_RUNTIME_DIR", s(f.root.path()));
    if let Some(egl) = &o.egl {
        f.set("__EGL_VENDOR_LIBRARY_FILENAMES", s(egl));
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "NO_AT_BRIDGE",
        "GTK_A11Y",
        "AT_SPI_BUS_ADDRESS",
    ] {
        f.env.remove(key);
    }
    f.start_bus()?;
    Ok(f)
}

pub(super) fn launch_bus(o: &Options, f: &mut Session) -> Result<Connection> {
    f.launch(
        &s(&o.atspi.join("libexec/at-spi-bus-launcher")),
        &["--launch-immediately"],
        "a11y.log",
        false,
    )?;
    let session = bus(f
        .env
        .get("DBUS_SESSION_BUS_ADDRESS")
        .ok_or("Private bus missing")?)?;
    wait("private accessibility bus", 15, || {
        Ok(owned(&session, "org.a11y.Bus")?.then_some(()))
    })?;
    let status = Proxy::new(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status")?;
    status.set_property("IsEnabled", true)?;
    Ok(session)
}

pub(super) fn registry(o: &Options, f: &mut Session, service: &Proxy<'_>) -> Result<Connection> {
    let address: String = service.call("GetAddress", &())?;
    ensure(
        address.starts_with(&format!("unix:path={}/", f.root.path().display())),
        "AT-SPI bus escaped private runtime",
    )?;
    f.set("AT_SPI_BUS_ADDRESS", address.clone());
    f.launch(
        &s(&o.atspi.join("libexec/at-spi2-registryd")),
        &[],
        "registry.log",
        false,
    )?;
    let accessibility = bus(&address)?;
    wait("private accessibility registry", 15, || {
        Ok(owned(&accessibility, "org.a11y.atspi.Registry")?.then_some(()))
    })?;
    Ok(accessibility)
}
