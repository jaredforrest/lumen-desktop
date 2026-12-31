use super::{
    BufRead, BufReader, Command, DisplayResult, Duration, Path, Stdio, Value, Write, apply_one, fs,
    identity, lock, now, output_data, pending_path, read, revert, setting, settings, thread,
    validate,
};
pub(super) fn guard(token: &str) -> DisplayResult<()> {
    let pending = pending_path()?;
    println!("ready");
    std::io::stdout()
        .flush()
        .map_err(|error| error.to_string())?;
    loop {
        let state = read(&pending);
        if state["token"] != token {
            return Ok(());
        }
        if state["confirmed"] == true {
            if retire_if_active(&state, &pending, token)? {
                return Ok(());
            }
        }
        let extra = if state["confirmed"] == true {
            7200.0
        } else {
            0.0
        };
        if now()? >= state["deadline"].as_f64().unwrap_or(0.0) + extra {
            let _lock = lock(&pending)?;
            return revert(&pending, Some(token));
        }
        thread::sleep(Duration::from_millis(250));
    }
}

fn retire_if_active(state: &Value, pending: &Path, token: &str) -> DisplayResult<bool> {
    // Activation may restart the requesting shell. This independent
    // guard retires its confirmation once the new generation is live.
    let candidate = &state["candidate"];
    let active = read(Path::new("/etc/nix/desktop-settings.json"));
    if candidate["name"]
        .as_str()
        .is_some_and(|name| active["displays"][name] == *candidate)
    {
        let _lock = lock(pending)?;
        if read(pending)["token"] == token {
            fs::remove_file(pending).map_err(|error| error.to_string())?;
        }
        return Ok(true);
    }
    Ok(false)
}
fn restore_saved() -> DisplayResult<()> {
    if pending_path()?.exists() {
        return Ok(());
    }
    let current = output_data()?;
    if let Some(layouts) = settings(&["read"])?["displays"].as_object() {
        for value in layouts.values() {
            restore_screen(value, &current);
        }
    }
    Ok(())
}

fn restore_screen(value: &Value, current: &[Value]) {
    if !value.is_object() {
        return;
    }
    if let Some(screen) = current
        .iter()
        .find(|screen| screen["active"] == true && identity(screen) == value["identity"])
    {
        if setting(screen).ok().as_ref() != Some(value) {
            if let Ok(candidate) = validate(value, current) {
                let _ = apply_one(&candidate);
            }
        }
    }
}
pub(super) fn watch() -> DisplayResult<()> {
    restore_saved()?;
    let mut child = Command::new("swaymsg")
        .args(["-m", "-r", "-t", "subscribe", "[\"output\"]"])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let stdout = child.stdout.take().ok_or("No Sway subscription")?;
    for line in BufReader::new(stdout).lines() {
        line.map_err(|error| error.to_string())?;
        thread::sleep(Duration::from_millis(300));
        restore_saved()?;
    }
    Ok(())
}
