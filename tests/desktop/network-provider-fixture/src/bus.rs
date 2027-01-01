use super::*;

pub(super) fn config(root: &Path, provider: &Path) -> Result<PathBuf> {
    let config = root.join("bus.conf");
    let xml = format!(
        "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth>\
        <servicedir>{}/share/dbus-1/services</servicedir><policy context=\"default\"><allow send_destination=\"*\"/>\
        <allow receive_sender=\"*\"/><allow own=\"*\"/></policy></busconfig>",
        root.display(),
        provider.display()
    );
    fs::write(&config, xml)?;
    Ok(config)
}
