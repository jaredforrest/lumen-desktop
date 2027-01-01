use super::*;

pub(super) fn command_env(command: &mut Command, root: &Path, address: &str) {
    command
        .env("HOME", root)
        .env("XDG_RUNTIME_DIR", root)
        .env("DBUS_SESSION_BUS_ADDRESS", address)
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/no-system-bus", root.display()),
        )
        .env("SWAYSOCK", root.join("ipc.sock"));
}
pub(super) fn run_client(
    package: &Path,
    root: &Path,
    address: &str,
    arguments: &[&str],
) -> Result<(i32, Value)> {
    let mut command = Command::new(package.join("bin/lumen-reader-command"));
    command.args(arguments);
    command_env(&mut command, root, address);
    let output = command.output()?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    Ok((
        output
            .status
            .code()
            .ok_or("Reader client ended by signal")?,
        value,
    ))
}
pub(super) fn commands(root: &Path) -> Result<Vec<Value>> {
    let path = root.join("commands.jsonl");
    if !path.exists() {
        return Ok(Vec::new());
    }
    fs::read_to_string(path)?
        .lines()
        .map(|line| serde_json::from_str(line).map_err(Into::into))
        .collect()
}
pub(super) enum LockState {
    Unlocked,
    Locked,
    Unavailable,
}
pub(super) fn write_state(root: &Path, state: LockState, revision: u32) -> Result<()> {
    let (available, locked) = match state {
        LockState::Unlocked => (true, false),
        LockState::Locked => (true, true),
        LockState::Unavailable => (false, true),
    };
    fs::write(
        root.join("lock.json"),
        json!({"available":available,"locked":locked,"revision":revision}).to_string(),
    )?;
    Ok(())
}
