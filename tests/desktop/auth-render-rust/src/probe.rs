use super::*;

pub(super) fn address(f: &mut Fixture) -> Result<String> {
    let address_reply = f.call(&[
        "gdbus",
        "call",
        "--session",
        "--dest",
        "org.a11y.Bus",
        "--object-path",
        "/org/a11y/bus",
        "--method",
        "org.a11y.Bus.GetAddress",
    ])?;
    let address = regex::Regex::new("'(unix:[^']+)'")?;
    let address = address
        .captures(&address_reply)
        .map(|capture| capture[1].to_owned())
        .ok_or("Accessibility bus address missing")?;
    require(
        address.starts_with(&format!("unix:path={}/", f.runtime.display())),
        "Accessibility bus escaped private runtime",
    )?;
    f.env.insert("AT_SPI_BUS_ADDRESS".into(), address.clone());
    Ok(address)
}

pub(super) fn registry(f: &mut Fixture, deadline: Instant, address: &str) -> Result<()> {
    let services = PathBuf::from(env::var("LUMEN_TEST_A11Y_SERVICES")?);
    let atspi = services
        .ancestors()
        .nth(3)
        .ok_or("Accessibility package root missing")?;
    f.launch(
        &[&path(&atspi.join("libexec/at-spi2-registryd"))],
        "registry",
    )?;
    loop {
        let owned = f.call(&[
            "gdbus",
            "call",
            "--address",
            address,
            "--dest",
            "org.freedesktop.DBus",
            "--object-path",
            "/org/freedesktop/DBus",
            "--method",
            "org.freedesktop.DBus.NameHasOwner",
            "org.a11y.atspi.Registry",
        ])?;
        if owned.contains("true") {
            break;
        }
        require(Instant::now() < deadline, "Accessibility registry missing")?;
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

pub(super) fn compositor(
    options: &Options,
    f: &mut Fixture,
    conf: &std::path::Path,
    started: Instant,
    deadline: Instant,
) -> Result<(f64, usize)> {
    let compositor_offset_ms = started.elapsed().as_secs_f64() * 1000.0;
    let compositor = f.children.len();
    f.launch(
        &[
            &path(options.sway.as_ref().unwrap()),
            "--unsupported-gpu",
            "-c",
            &path(conf),
        ],
        "sway",
    )?;
    let (socket, display) = loop {
        let display = fs::read_dir(&f.runtime)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .find(|name| name.starts_with("wayland-") && !name.ends_with(".lock"));
        if let (Ok(socket), Some(display)) = (f.socket("sway-ipc"), display) {
            break (socket, display);
        }
        require(
            Instant::now() < deadline,
            "Private compositor endpoints missing",
        )?;
        thread::sleep(Duration::from_millis(5));
    };
    f.env.insert("SWAYSOCK".into(), path(&socket));
    f.env.insert("WAYLAND_DISPLAY".into(), display);
    // A real machine already has a keyboard. Attach one without sending input.
    f.launch(&["wtype", "-s", "20000"], "keyboard")?;
    Ok((compositor_offset_ms, compositor))
}

pub(super) fn focused(
    out: &Path,
    f: &mut Fixture,
    deadline: Instant,
    compositor: usize,
) -> Result<()> {
    loop {
        let log = fs::read_to_string(out.join("greeter.log")).unwrap_or_default();
        if log.contains("lumen-auth-startup phase=focused-frame") {
            break;
        }
        require(
            Instant::now() < deadline,
            format!("Focused prompt missing: {log}"),
        )?;
        require(
            f.children[compositor].try_wait()?.is_none(),
            "Compositor exited before prompt",
        )?;
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

pub(super) fn accessible(f: &mut Fixture, deadline: Instant, address: &str) -> Result<()> {
    loop {
        let apps = f.call(&[
            "gdbus",
            "call",
            "--address",
            address,
            "--dest",
            "org.a11y.atspi.Registry",
            "--object-path",
            "/org/a11y/atspi/accessible/root",
            "--method",
            "org.a11y.atspi.Accessible.GetChildren",
        ])?;
        if apps.contains("/org/a11y/atspi/accessible/") {
            break;
        }
        require(
            Instant::now() < deadline,
            "Prompt not exposed on accessibility bus",
        )?;
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}
