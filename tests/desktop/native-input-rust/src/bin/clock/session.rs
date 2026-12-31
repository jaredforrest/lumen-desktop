use super::*;

pub(super) fn start(o: &Opt, f: &mut Session) -> Result<()> {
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
    ]);
    if let Some(egl) = &o.egl {
        f.set("__EGL_VENDOR_LIBRARY_FILENAMES", s(egl))
    }
    for name in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "NO_AT_BRIDGE",
        "GTK_A11Y",
        "AT_SPI_BUS_ADDRESS",
    ] {
        f.env.remove(name);
    }
    f.start_bus()?;
    f.launch(
        &s(&o.atspi.join("libexec/at-spi-bus-launcher")),
        &["--launch-immediately"],
        "a11y.log",
        false,
    )?;
    Ok(())
}

pub(super) fn connect(f: &mut Session) -> Result<Connection> {
    let bus = connect_bus(
        f.env
            .get("DBUS_SESSION_BUS_ADDRESS")
            .ok_or("Session bus address")?,
    )?;
    wait("private accessibility bus", 15, || {
        Ok(owner(&bus, "org.a11y.Bus")?.then_some(()))
    })?;
    let status = Proxy::new(&bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status")?;
    status.set_property("IsEnabled", true)?;
    Ok(bus)
}

pub(super) fn registry(o: &Opt, f: &mut Session, address: &str) -> Result<Connection> {
    f.launch(
        &s(&o.atspi.join("libexec/at-spi2-registryd")),
        &[],
        "registry.log",
        false,
    )?;
    let registry = connect_bus(address)?;
    wait("private accessibility registry", 15, || {
        Ok(owner(&registry, "org.a11y.atspi.Registry")?.then_some(()))
    })?;
    Ok(registry)
}

pub(super) fn compositor(o: &Opt, out: &std::path::Path, f: &mut Session) -> Result<usize> {
    let config = out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x800\nseat seat0 fallback true\nfocus_follows_mouse no\nfor_window [all] \
            floating enable\n",
    )?;
    f.launch(
        &s(&o.sway),
        &["-d", "--unsupported-gpu", "-c", &s(&config)],
        "sway.log",
        false,
    )?;
    f.wait_sway(1)?;
    f.launch("wtype", &["-s", "60000"], "keyboard.log", false)?;
    let pointer = f.launch(
        &s(&o.pointer),
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    f.write(pointer, "m 0 0\n")?;
    wait("virtual pointer registration", 15, || {
        Ok(fs::read_to_string(out.join("sway.log"))?
            .contains("adding virtual pointer: '0:0:wlr_virtual_pointer_v1'")
            .then_some(()))
    })?;
    Ok(pointer)
}

pub(super) fn client(
    out: &std::path::Path,
    f: &mut Session,
    source: &std::path::Path,
) -> Result<u32> {
    f.launch("quickshell", &["-p", &s(source)], "shell.log", false)?;
    let client_file = out.join("client.qml");
    fs::write(
        &client_file,
        "import Quickshell\nimport QtQuick\nShellRoot {FloatingWindow {visible:true;title:\"Clock return \
            target\";implicitWidth:500;implicitHeight:320;Rectangle {anchors.fill:parent;color:\"#334455\";TextInput \
            {anchors.centerIn:parent;focus:true;text:\"Synthetic return target\"}}}}",
    )?;
    let index = f.launch("quickshell", &["-p", &s(&client_file)], "client.log", false)?;
    let client = f.child_pid(index);
    Ok(client)
}

pub(super) fn launch(
    o: &Opt,
    out: &std::path::Path,
    f: &mut Session,
    source: &std::path::Path,
) -> Result<(usize, u32)> {
    let pointer = session::compositor(o, out, f)?;

    let client = session::client(out, f, source)?;

    Ok((pointer, client))
}
