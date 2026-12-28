use super::*;
pub(super) fn hint(options: &Options, shell_pid: u32, envs: &Environment) -> Result<()> {
    wait("owned current keyboard and effective default hint", || {
        let value = state(shell_pid, envs)?;
        fs::write(
            options.output.join("default-native-seats.json"),
            call("swaymsg", &["-r", "-t", "get_seats"], envs)?,
        )?;
        fs::write(
            options.output.join("default-hint-observation.json"),
            serde_json::to_vec_pretty(&value)?,
        )?;
        Ok((value["layout"]["available"] == true && value["hint"] == "Ctrl+Super+F").then_some(()))
    })?;
    require(
        state(shell_pid, envs)?["hint"] == "Ctrl+Super+F",
        "Default hint changed",
    )?;
    Ok(())
}
pub(super) fn dispatch(
    keyboard: &mut Keyboard,
    children: &mut Children,
    envs: &Environment,
) -> Result<()> {
    keyboard.key(children, "f")?;
    wait("default exact dispatch", || {
        Ok(window(envs)?
            .and_then(|row| row["fullscreen_mode"].as_i64())
            .is_some_and(|mode| mode > 0)
            .then_some(()))
    })?;
    keyboard.key(children, "f")?;
    wait("default reverse toggle", || {
        Ok(window(envs)?
            .and_then(|row| row["fullscreen_mode"].as_i64())
            .is_some_and(|mode| mode == 0)
            .then_some(()))
    })?;
    Ok(())
}
pub(super) fn menu(
    options: &Options,
    id: u64,
    shell_pid: u32,
    keyboard: &mut Keyboard,
    children: &mut Children,
    envs: &Environment,
) -> Result<()> {
    focus(id, shell_pid, envs)?;
    audit(shell_pid, "open", envs)?;
    wait("actual owned menu painted effective hint", || {
        let row = state(shell_pid, envs)?;
        Ok((row["menu"] == "Window"
            && row["painted"].as_array().is_some_and(|texts| {
                texts.iter().any(|text| {
                    text.as_str()
                        .is_some_and(|text| text.contains("Ctrl+Super+X"))
                })
            }))
        .then_some(()))
    })?;
    call(
        "grim",
        &[options
            .output
            .join("menu-hint.png")
            .to_str()
            .ok_or("Invalid image output")?],
        envs,
    )?;
    keyboard.key(children, "Escape")?;
    wait("menu dismissed", || {
        Ok((state(shell_pid, envs)?["menu"] == "").then_some(()))
    })?;
    Ok(())
}
pub(super) fn invalid_metadata(
    registry: &Path,
    envs: &Environment,
    shell_pid: u32,
    id: u64,
    pid: u64,
) -> Result<()> {
    fs::write(registry, "{bad")?;
    wait("invalid metadata clears hints", || {
        let row = state(shell_pid, envs)?;
        Ok((row["available"] == false && row["hint"] == "").then_some(()))
    })?;
    let final_target = window(envs)?.ok_or("Target vanished")?;
    require(
        final_target["id"] == id && final_target["pid"] == pid,
        "Invalid registry retargeted a window",
    )?;
    Ok(())
}
