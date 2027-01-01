use super::*;
pub(super) struct Processes(pub Vec<Child>);
impl Drop for Processes {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
pub(super) fn command_env(command: &mut Command, root: &Path, address: &str) {
    command
        .env("HOME", root)
        .env("XDG_RUNTIME_DIR", root)
        .env("DBUS_SYSTEM_BUS_ADDRESS", address)
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/absent-session", root.display()),
        );
    for part in ["CONFIG", "STATE", "CACHE", "DATA"] {
        command.env(format!("XDG_{part}_HOME"), root.join(part.to_lowercase()));
    }
}

pub(super) fn launcher<'a>(
    current: &'a Path,
    root: &'a Path,
    address: &'a str,
    output: &'a Path,
) -> impl Fn(u8, &mut Processes) -> Result<()> + 'a {
    move |index: u8, processes: &mut Processes| -> Result<()> {
        let mut cmd = Command::new(current);
        cmd.arg("--serve");
        command_env(&mut cmd, root, address);
        cmd.stdout(File::create(output.join(format!("provider-{index}.log")))?)
            .stderr(Stdio::null());
        processes.0.push(cmd.spawn()?);
        Ok(())
    }
}
