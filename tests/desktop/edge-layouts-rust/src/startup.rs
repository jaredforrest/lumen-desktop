use super::*;

pub(super) fn verify_boundary(options: &Options) -> Result<()> {
    let boundary: Value =
        serde_json::from_slice(&fs::read(options.output.join("namespace-boundary.json"))?)?;
    require(
        options.output == Path::new("/artifacts")
            && namespaces()? == boundary["current"]
            && fs::read_to_string("/proc/sys/kernel/hostname")?.trim() == "fixture"
            // SAFETY: This credential query takes no arguments and returns the user ID by value.
            && unsafe { libc::getuid() } != 0,
        "Native children require the observed private boundary",
    )?;
    Ok(())
}

pub(super) fn launch(
    options: &Options,
    values: &BTreeMap<String, String>,
    children: &mut Children,
) -> Result<()> {
    let config = options.output.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x720 position 0 0\noutput HEADLESS-2 resolution 1000x800 position 1280 \
            0\nseat seat0 fallback true\nfloating_modifier Mod4 normal\ndefault_border normal 2\n",
    )?;
    children.launch(
        &options.sway,
        &[
            "--unsupported-gpu",
            "-c",
            config.to_str().ok_or("Sway config path invalid")?,
        ],
        values,
        &options.output.join("sway.log"),
        false,
    )?;
    Ok(())
}

pub(super) fn sockets(
    private: &Path,
    values: &mut BTreeMap<String, String>,
    swaymsg: &std::path::Path,
) -> Result<PathBuf> {
    let socket = wait("Sway socket", || first_file(private, "sway-ipc.", ".lock"))?;
    values.insert("SWAYSOCK".into(), socket.display().to_string());
    let display = wait("Wayland display", || {
        first_file(private, "wayland-", ".lock")
    })?;
    values.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Display name invalid")?
            .to_string_lossy()
            .into_owned(),
    );
    let version: Value =
        serde_json::from_str(&call(swaymsg, &["-r", "-t", "get_version"], values)?)?;
    require(
        version["native_edge_tiling"] == true,
        "Native edge tiling capability missing",
    )?;
    Ok(socket)
}

pub(super) fn clients(
    options: &Options,
    values: &BTreeMap<String, String>,
    children: &mut Children,
    socket: &std::path::Path,
) -> Result<(Subscriber, usize)> {
    if let Some(qs) = &options.quickshell {
        let bar = options.output.join("bar.qml");
        fs::write(&bar, include_str!("../bar.qml"))?;
        children.launch(
            qs,
            &["-p", bar.to_str().ok_or("Bar path invalid")?],
            values,
            &options.output.join("bar.log"),
            false,
        )?;
        thread::sleep(Duration::from_millis(500));
    }
    let subscriber = Subscriber::new(socket)?;
    let pointer = children.launch(
        &options.pointer,
        &["pointer", "move", "0", "0"],
        values,
        &options.output.join("pointer.log"),
        true,
    )?;
    thread::sleep(Duration::from_millis(150));
    Ok((subscriber, pointer))
}

impl<'a> Fixture<'a> {
    pub(super) fn new(options: &'a Options) -> Result<Self> {
        verify_boundary(options)?;
        let private = options.private.as_ref().ok_or("Private runtime required")?;
        let mut values = env::vars().collect::<BTreeMap<_, _>>();
        require(
            values
                .get("DBUS_SESSION_BUS_ADDRESS")
                .is_some_and(|address| address.starts_with("unix:")),
            "Private session bus required",
        )?;
        let swaymsg = immutable_file(
            &options
                .sway
                .parent()
                .ok_or("Compositor directory missing")?
                .join("swaymsg"),
        )?;
        let foot = program("foot", &values)?;
        let grim = program("grim", &values)?;
        let mut children = Children(Vec::new());
        launch(options, &values, &mut children)?;
        let socket = sockets(private, &mut values, &swaymsg)?;
        let (subscriber, pointer) = clients(options, &values, &mut children, &socket)?;
        let mut fixture = Self {
            options,
            values,
            swaymsg,
            foot,
            grim,
            children,
            subscriber,
            pointer,
            subject_app: "edge-test".into(),
            cid: 0,
        };
        fixture.children.launch(
            &fixture.foot,
            &[
                "-o",
                "resize-by-cells=no",
                "--font=DejaVu Sans Mono:size=12",
                "--app-id=edge-test",
                "sleep",
                "180",
            ],
            &fixture.values,
            &options.output.join("foot.log"),
            false,
        )?;
        fixture.cid = id(&wait("edge subject", || fixture.window())?)?;
        Ok(fixture)
    }
}
