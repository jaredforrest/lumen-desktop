use super::*;
impl<'a> Fixture<'a> {
    pub(super) fn new(options: &'a Options) -> Result<Self> {
        let private = options.private.as_ref().ok_or("Private runtime required")?;
        let mut values = env::vars().collect::<BTreeMap<_, _>>();
        require(
            values
                .get("DBUS_SESSION_BUS_ADDRESS")
                .is_some_and(|address| address.starts_with("unix:")),
            "Private session bus required",
        )?;
        let swaymsg = options
            .sway
            .parent()
            .ok_or("Sway package path missing")?
            .join("swaymsg");
        require(swaymsg.is_file(), "Pinned compositor IPC command missing")?;
        let mut children = Children(Vec::new());
        compositor(options, private, &mut values, &mut children)?;
        let version: Value =
            serde_json::from_str(&call(&swaymsg, &["-r", "-t", "get_version"], &values)?)?;
        require(
            version["native_window_relationships"] == true,
            "Native relationships capability missing",
        )?;
        let client = children.launch(
            &options.client,
            &[],
            &values,
            &options.output.join("client.log"),
            true,
        )?;
        let fixture = Self {
            options,
            values,
            swaymsg,
            children,
            client,
        };
        wait("four relationship windows", || {
            Ok((fixture.observed()?.len() == 4).then_some(()))
        })?;
        // Keep a virtual keyboard device present throughout focus transitions.
        let mut fixture = fixture;
        fixture.children.launch(
            &options.keyboard,
            &["-s", "60000"],
            &fixture.values,
            &options.output.join("keyboard.log"),
            false,
        )?;
        Ok(fixture)
    }
}
fn compositor(
    options: &Options,
    private: &Path,
    values: &mut Environment,
    children: &mut Children,
) -> Result<()> {
    let config = options.output.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1440x1000\nxwayland disable\nseat seat0 fallback true\nfocus_follows_mouse no\n",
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
    let socket = wait("Sway socket", || first_file(private, "sway-ipc", ".lock"))?;
    values.insert("SWAYSOCK".into(), socket.display().to_string());
    let display = wait("Wayland display", || {
        first_file(private, "wayland-", ".lock")
    })?;
    values.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Display filename invalid")?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(())
}
