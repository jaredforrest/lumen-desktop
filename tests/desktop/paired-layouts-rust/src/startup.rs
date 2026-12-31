use super::*;

impl<'a> Fixture<'a> {
    pub(super) fn new(options: &'a Options) -> Result<Self> {
        let private = options.private.as_ref().ok_or("Private runtime required")?;
        let mut values = env::vars().collect::<BTreeMap<_, _>>();
        require(
            values
                .get("DBUS_SESSION_BUS_ADDRESS")
                .is_some_and(|address| address.starts_with("unix:")),
            "Private D-Bus required",
        )?;
        let swaymsg = program("swaymsg", &values)?;
        let foot = program("foot", &values)?;
        let grim = program("grim", &values)?;
        let mut children = Children(Vec::new());
        let config = options.output.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 1280x720 position 0 0\noutput HEADLESS-2 resolution 1000x800 position 1280 \
                0\nseat seat0 fallback true\ndefault_border normal 2\nno_focus [app_id=\"pair-no-focus\"]\n",
        )?;
        children.launch(
            &options.sway,
            &[
                "--unsupported-gpu",
                "-c",
                config.to_str().ok_or("Sway config path invalid")?,
            ],
            &values,
            &options.output.join("sway.log"),
            false,
        )?;
        sockets(private, &mut values)?;
        let mut fixture = Self {
            options,
            values,
            swaymsg,
            foot,
            grim,
            children,
            pointer: usize::MAX,
        };
        require(
            fixture.query("get_version")?["native_paired_layouts"] == true,
            "Native paired layout capability missing",
        )?;
        fixture.pointer = fixture.children.launch(
            &options.pointer,
            &["pointer", "move", "0", "0"],
            &fixture.values,
            &options.output.join("pointer.log"),
            true,
        )?;
        fixture.motion(0.0, 0.0)?;
        Ok(fixture)
    }
}

fn sockets(private: &Path, values: &mut BTreeMap<String, String>) -> Result<()> {
    let socket = wait("Sway socket", || first_file(private, "sway-ipc", ".lock"))?;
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
    Ok(())
}
