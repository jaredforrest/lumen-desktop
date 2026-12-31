use super::*;
pub(super) fn export(
    options: &Options,
    before: &Value,
    registry: &Path,
    config: &Path,
    envs: &Environment,
) -> Result<(Value, String, Value, String)> {
    let default_runtime = wait("Actual default configuration load witness", || {
        let value = runtime_witness(before, envs)?;
        Ok((value["confirmed"] == true).then_some(value))
    })?;
    let old_configuration = fs::read_to_string(config)?;
    let after = install("rebound", options, registry, config)?;
    let valid_rebound_configuration = fs::read_to_string(config)?;
    let exported_only = runtime_witness(&after, envs)?;
    require(
        exported_only["confirmed"] == false,
        "Published exports without reload claimed active dispatch",
    )?;
    fs::write(
        options.output.join("export-only.json"),
        serde_json::to_vec_pretty(&exported_only)?,
    )?;
    Ok((
        default_runtime,
        old_configuration,
        after,
        valid_rebound_configuration,
    ))
}
pub(super) fn invalid_reload(
    old_configuration: String,
    config: &Path,
    after: &Value,
    before: &Value,
    envs: &Environment,
) -> Result<Value> {
    fs::write(
        config,
        format!(
            "{old_configuration}\ninvalid_shortcut_fixture_command\nexec_always --no-startup-id {}\n",
            after["runtimeCommand"].as_str().unwrap()
        ),
    )?;
    call("swaymsg", &["reload"], envs)?;
    let invalid = wait("Actual compositor configuration error guard", || {
        let value: Value =
            serde_json::from_str(&call("swaymsg", &["-t", "get_config", "-r"], envs)?)?;
        Ok((value["lumen_config_valid"] == false).then_some(value))
    })?;
    require(
        runtime_witness(after, envs)?["confirmed"] == false
            && runtime_witness(before, envs)?["confirmed"] == false,
        "Invalid reload received a runtime acknowledgement",
    )?;
    Ok(invalid)
}
pub(super) fn old_binding(
    id: u64,
    shell_pid: u32,
    keyboard: &mut Keyboard,
    children: &mut Children,
    envs: &Environment,
) -> Result<()> {
    focus(id, shell_pid, envs)?;
    keyboard.key(children, "f")?;
    wait("Old dispatch retained in invalid-reload fixture", || {
        Ok(window(envs)?
            .and_then(|w| w["fullscreen_mode"].as_i64())
            .is_some_and(|mode| mode > 0)
            .then_some(()))
    })?;
    keyboard.key(children, "f")?;
    wait("Old dispatch reset after negative", || {
        Ok(window(envs)?
            .is_some_and(|w| w["fullscreen_mode"] == 0)
            .then_some(()))
    })?;
    Ok(())
}
pub(super) fn reload(
    options: &Options,
    invalid: &Value,
    default_runtime: &Value,
    config: &Path,
    valid_rebound_configuration: String,
    envs: &Environment,
    after: &Value,
) -> Result<()> {
    fs::write(
        options.output.join("invalid-reload.json"),
        serde_json::to_vec_pretty(
            &json!({"loaded":invalid,"oldRuntime":default_runtime,"oldBindingRetained":true,
                    "scope":"Old binding deliberately retained in invalid input; no atomic reload rollback claim"}),
        )?,
    )?;
    fs::write(config, valid_rebound_configuration)?;
    call("swaymsg", &["reload"], envs)?;
    let rebound_runtime = wait("Actual rebound configuration load witness", || {
        let value = runtime_witness(after, envs)?;
        Ok((value["confirmed"] == true).then_some(value))
    })?;
    fs::write(
        options.output.join("runtime-reload.json"),
        serde_json::to_vec_pretty(&rebound_runtime)?,
    )?;
    Ok(())
}
pub(super) fn rebound(
    shell_pid: u32,
    id: u64,
    keyboard: &mut Keyboard,
    children: &mut Children,
    envs: &Environment,
) -> Result<()> {
    wait("consumer rebind watched", || {
        Ok((state(shell_pid, envs)?["hint"] == "Ctrl+Super+X").then_some(()))
    })?;
    focus(id, shell_pid, envs)?;
    keyboard.key(children, "f")?;
    thread::sleep(Duration::from_millis(250));
    require(
        window(envs)?.ok_or("Window lost")?["fullscreen_mode"] == 0,
        "Old binding still active",
    )?;
    keyboard.key(children, "x")?;
    wait("new physical binding dispatch", || {
        Ok(window(envs)?
            .and_then(|row| row["fullscreen_mode"].as_i64())
            .is_some_and(|mode| mode > 0)
            .then_some(()))
    })?;
    keyboard.key(children, "x")?;
    wait("new binding reverse toggle", || {
        Ok(window(envs)?
            .and_then(|row| row["fullscreen_mode"].as_i64())
            .is_some_and(|mode| mode == 0)
            .then_some(()))
    })?;
    Ok(())
}
