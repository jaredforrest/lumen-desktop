use super::*;

fn private_environment(root: &Path) -> BTreeMap<String, String> {
    let mut values = files_session::private_environment(root);
    values.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", root.display()),
    );
    values
}
pub(super) fn outer(options: &Options) -> Result<()> {
    let private = tempfile::tempdir()?;
    let mut command = Command::new("timeout");
    command
        .arg("120s")
        .arg("dbus-run-session")
        .arg("--")
        .arg(env::current_exe()?);
    command
        .arg("--inside")
        .arg("--launcher")
        .arg(&options.launcher)
        .arg("--sway")
        .arg(&options.sway)
        .arg("--pointer-tool")
        .arg(&options.pointer);
    command.arg("--output").arg(&options.output);
    command
        .env_clear()
        .envs(private_environment(private.path()));
    if options.effects {
        command.arg("--effects");
    }
    let status = command.status()?;
    require(
        status.success(),
        &format!("Private batch rename fixture exited {status}"),
    )
}
