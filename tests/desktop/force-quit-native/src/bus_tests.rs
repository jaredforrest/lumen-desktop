use super::*;

#[test]
fn pinned_bus_publishes_only_its_own_activation_name() -> Result<()> {
    let result = Command::new(env!("LUMEN_TEST_TIMEOUT"))
        .args([
            "8s",
            env!("LUMEN_DBUS_RUN_SESSION"),
            "--",
            env!("LUMEN_TEST_DBUS_SEND"),
            "--session",
            "--print-reply",
            "--dest=org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus.ListActivatableNames",
        ])
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .output()?;
    if !result.status.success() {
        return Err(fail(format!(
            "Private session probe failed: {}",
            String::from_utf8_lossy(&result.stderr)
        )));
    }
    let output = String::from_utf8(result.stdout)?;
    if !(output.contains("string \"org.freedesktop.DBus\"")
        && output.matches("string \"").count() == 1)
    {
        return Err(fail(format!(
            "Host activation configuration escaped into private session: {output}"
        )));
    }
    Ok(())
}
