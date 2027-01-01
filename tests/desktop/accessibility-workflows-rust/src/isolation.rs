use super::*;

#[path = "../../fixture-support/accessibility/isolation.rs"]
mod private_bus;

pub(super) fn outer(opt: Opt) -> Result<i32> {
    let live = Path::new(&format!("/run/user/{}/at-spi/bus_0", unsafe {
        libc::getuid()
    }))
    .to_path_buf();
    let cmd = if opt.mode == "screen-reader-input" {
        let mut command = Command::new(opt.extra("--isolation-tool")?);
        command.args([
            "--user",
            "--map-current-user",
            "--pid",
            "--fork",
            "--mount-proc",
            "--kill-child",
            "--net",
            "dbus-run-session",
        ]);
        command
    } else {
        Command::new("dbus-run-session")
    };
    private_bus::run(opt, &live, cmd)
}
