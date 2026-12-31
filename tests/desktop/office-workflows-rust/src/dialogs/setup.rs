use super::*;

pub(super) fn configure_bus(
    environment: &BTreeMap<String, String>,
    address: &str,
) -> Result<&'static Path> {
    let config = Path::new(
        environment
            .get("XDG_CONFIG_HOME")
            .ok_or("Private XDG config missing")?,
    )
    .join("xdg-desktop-portal");
    fs::create_dir_all(&config)?;
    fs::write(
        config.join("portals.conf"),
        "[preferred]\ndefault=none\norg.freedesktop.impl.portal.FileChooser=gtk\n",
    )?;
    let bus_config = Path::new("/run/fixture/chooser-bus.conf");
    fs::write(
        bus_config,
        format!(
            "<busconfig><type>session</type><listen>{address}</listen><auth>EXTERNAL</auth><policy \
                context=\"default\"><allow own=\"*\"/><allow send_destination=\"*\"/><allow \
                receive_sender=\"*\"/></policy></busconfig>"
        ),
    )?;
    Ok(bus_config)
}
pub(super) fn configure_desktop(
    environment: &mut BTreeMap<String, String>,
    address: &str,
    data: PathBuf,
    tools: &Value,
) -> Result<()> {
    let icon_dirs = tools["iconData"]
        .as_array()
        .ok_or("Chooser icon data missing")?
        .iter()
        .map(|value| immutable_dir(value.as_str().ok_or("Icon path")?))
        .collect::<Result<Vec<_>>>()?;
    environment.insert("DBUS_SESSION_BUS_ADDRESS".into(), address.into());
    environment.insert(
        "XDG_DATA_DIRS".into(),
        std::iter::once(data)
            .chain(icon_dirs)
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(":"),
    );
    for (key, value) in [
        ("XDG_CURRENT_DESKTOP", "GNOME"),
        ("GIO_USE_VFS", "local"),
        ("GSETTINGS_BACKEND", "memory"),
        ("GTK_USE_PORTAL", "0"),
    ] {
        environment.insert(key.into(), value.into());
    }
    environment.insert(
        "FONTCONFIG_FILE".into(),
        tools["fontConfig"]
            .as_str()
            .ok_or("Font config missing")?
            .into(),
    );
    Ok(())
}
pub(super) fn start_providers(
    address: &str,
    binaries: &BTreeMap<&str, PathBuf>,
    output: &Path,
    environment: &BTreeMap<String, String>,
    children: &mut Vec<Child>,
) -> Result<()> {
    let connection = zbus::blocking::connection::Builder::address(address)?.build()?;
    let proxy = zbus::blocking::Proxy::new(
        &connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )?;
    children.push(launch(
        &binaries["backend"],
        &[],
        "chooser-backend",
        output,
        environment,
    )?);
    wait("owned GTK chooser backend", || {
        Ok(proxy.call::<_, _, bool>(
            "NameHasOwner",
            &("org.freedesktop.impl.portal.desktop.gtk",),
        )?)
    })?;
    children.push(launch(
        &binaries["portal"],
        &[],
        "chooser-portal",
        output,
        environment,
    )?);
    wait("owned standard chooser portal", || {
        Ok(proxy.call::<_, _, bool>("NameHasOwner", &("org.freedesktop.portal.Desktop",))?)
    })?;
    Ok(())
}
