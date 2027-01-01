//! Launch a single private socket in the fixture's disposable /run/fixture.
use super::*;

pub(super) fn start(
    fixture: &mut Fixture,
    socket: &str,
    launch: impl FnOnce(&mut Fixture, &[&str]) -> Result<usize>,
) -> Result<()> {
    let bus = fixture.opt.output.join("bus.conf");
    let address = format!("unix:path={socket}");
    let policy = format!(
        "<busconfig><type>session</type><listen>{address}</listen><auth>EXTERNAL</auth>\
        <policy context=\"default\"><allow own=\"*\"/><allow send_destination=\"*\"/>\
        <allow receive_sender=\"*\"/></policy></busconfig>"
    );
    fs::write(&bus, policy)?;
    fixture.env.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        "unix:path=/run/fixture/no-system-bus".into(),
    );
    launch(
        fixture,
        &["--nofork", &format!("--config-file={}", bus.display())],
    )?;
    wait("private bus", || {
        Ok(Path::new(socket).exists().then_some(()))
    })?;
    fixture
        .env
        .insert("DBUS_SESSION_BUS_ADDRESS".into(), address);
    Ok(())
}
