use super::*;

pub(super) fn isolation(o: &Opt) -> Result<()> {
    // SAFETY: getuid has no arguments and returns the real UID of this process.
    ensure(unsafe { libc::getuid() } != 0, "Root isolation identity")?;
    ensure(
        fs::read_link("/proc/self/ns/net")?.display().to_string() != o.parent_net,
        "Network namespace not private",
    )?;
    ensure(!Path::new("/.old-root").exists(), "Old root exposed")?;
    for dev in ["dri", "snd", "video0"] {
        ensure(
            !Path::new("/dev").join(dev).exists(),
            format!("Hardware device exposed: {dev}"),
        )?;
    }
    ensure(
        fs::metadata("/dev/pts/ptmx")?.file_type().is_char_device(),
        "Private PTY missing",
    )?;
    ensure(
        Path::new("/dev/udmabuf").exists() == o.effects,
        "Software allocator mismatch",
    )?;
    Ok(())
}

pub(super) fn interfaces() -> Result<()> {
    let mut ifnames = Vec::new();
    // SAFETY: On success the array ends at index zero. Every earlier entry
    // has a live NUL-terminated name, copied before freeing the array once.
    unsafe {
        let ptr = libc::if_nameindex();
        ensure(!ptr.is_null(), "Interface inventory failed")?;
        let mut p = ptr;
        while (*p).if_index != 0 {
            ifnames.push(
                std::ffi::CStr::from_ptr((*p).if_name)
                    .to_string_lossy()
                    .into_owned(),
            );
            p = p.add(1);
        }
        libc::if_freenameindex(ptr);
    }
    ensure(
        ifnames == ["lo"],
        format!("Network interfaces: {ifnames:?}"),
    )?;
    Ok(())
}

pub(super) fn private_environment(o: &Opt) -> Result<BTreeMap<String, String>> {
    let out = &o.output;
    fs::create_dir(out)?;
    let home = PathBuf::from("/run/fixture/preferred-zoom-home");
    fs::create_dir_all(&home)?;
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700))?;
    let mut env = env::vars().collect::<BTreeMap<_, _>>();
    env.insert("HOME".into(), home.display().to_string());
    env.insert("XDG_RUNTIME_DIR".into(), home.display().to_string());
    for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
        let path = home.join(key.to_lowercase());
        fs::create_dir_all(&path)?;
        env.insert(format!("XDG_{key}_HOME"), path.display().to_string());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        env.remove(key);
    }
    Ok(env)
}

pub(super) fn launcher(o: &Opt, env: &mut BTreeMap<String, String>) -> Result<()> {
    let raw = Command::new(&o.launcher)
        .arg("--print-env0")
        .env_clear()
        .envs(&*env)
        .output()?;
    ensure(raw.status.success(), "Launcher environment failed")?;
    for row in raw.stdout.split(|b| *b == 0) {
        if let Some(i) = row.iter().position(|b| *b == b'=') {
            env.insert(
                String::from_utf8(row[..i].to_vec())?,
                String::from_utf8(row[i + 1..].to_vec())?,
            );
        }
    }
    Ok(())
}

pub(super) fn renderer(o: &Opt, env: &mut BTreeMap<String, String>) -> Result<()> {
    for (k, v) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
        ("WLR_RENDERER", if o.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if o.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        env.insert(k.into(), v.into());
    }
    if o.effects {
        env.insert(
            "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
            o.egl_vendor
                .as_ref()
                .ok_or("EGL vendor missing")?
                .display()
                .to_string(),
        );
    }
    Ok(())
}

impl Fixture {
    pub(super) fn new(o: Opt) -> Result<Self> {
        isolation(&o)?;

        interfaces()?;

        let out = &o.output;
        let mut env = private_environment(&o)?;

        launcher(&o, &mut env)?;

        renderer(&o, &mut env)?;

        let qml = out.join("subject.qml");
        fs::write(&qml, include_str!("../subject.qml"))?;
        let config = out.join("sway.conf");
        fs::write(
            &config,
            "font sans 10\noutput HEADLESS-1 resolution 1280x900 position 0 0\noutput HEADLESS-2 resolution 800x600 \
                position 1280 0\noutput * bg #29445b solid_color\nfor_window [app_id=\"org.quickshell\"] floating \
                enable\ndefault_floating_border normal 2\n",
        )?;
        Ok(Self {
            opt: o,
            env,
            processes: Vec::new(),
            records: Vec::new(),
            qml,
            pointer_index: None,
            owner_index: None,
            cid: 0,
            owner_pid: 0,
            identity: String::new(),
            before: Value::Null,
        })
    }
}
