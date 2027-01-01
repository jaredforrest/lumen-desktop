use super::*;

#[path = "../../fixture-support/accessibility/isolation.rs"]
mod private_bus;

pub(super) fn outer(opt: Opt) -> Result<i32> {
    let live = Path::new(&format!("/run/user/{}/at-spi/bus_0", unsafe {
        libc::getuid()
    }))
    .to_path_buf();
    let cmd = Command::new("dbus-run-session");
    private_bus::run(opt, &live, cmd)
}
