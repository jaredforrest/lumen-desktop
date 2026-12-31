use super::{Args, Command, LAUNCHER, Path, Value, atomic_write, env, fs, json};
fn run(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

mod frames;
pub(super) fn apply(
    state: &Path,
    args: &Args,
    data: &Value,
    mode: &str,
) -> Result<(Value, Vec<String>), String> {
    let colors = &data["palette"];
    let previous: Value = fs::read(state.join("appearance.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null);
    let mut launcher = LAUNCHER.to_string();
    for (key, value) in colors.as_object().ok_or("Invalid palette")? {
        launcher = launcher.replace(&format!("@{key}@"), value.as_str().ok_or("Invalid colour")?);
    }
    launcher = launcher.replace("@font@", data["font"].as_str().ok_or("Invalid font")?);
    atomic_write(&state.join("launcher.rasi"), &launcher)?;
    atomic_write(
        &state.join("appearance.json"),
        &format!(
            "{}\n",
            serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?
        ),
    )?;
    let mut warnings = Vec::new();
    // The scheduler must not reapply borders, effects and window rules when
    // the effective preferences have not changed. A new compositor socket
    // invalidates the receipt even when the user's preferences are identical.
    let socket = env::var("SWAYSOCK").unwrap_or_default();
    let socket_epoch = fs::metadata(&socket).ok().map(|info| {
        use std::os::unix::fs::MetadataExt;
        json!([info.dev(), info.ino(), info.ctime(), info.ctime_nsec()])
    });
    let applied_path = state.join("desktop-applied.json");
    let applied = json!({"appearance":data,"socket":socket,"epoch":socket_epoch});
    let last_applied: Value = fs::read(&applied_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null);
    if !args.no_desktop && last_applied != applied {
        set_desktop(args, data, mode, &mut warnings);
    }
    if !args.no_desktop && warnings.is_empty() {
        atomic_write(&applied_path, &applied.to_string())?;
    }

    Ok((previous, warnings))
}
fn set_desktop(args: &Args, data: &Value, mode: &str, warnings: &mut Vec<String>) {
    let prefs = &data["preferences"];
    let capabilities = capabilities();
    frames::set(
        args,
        &capabilities,
        &data["palette"],
        &data["windowsPreferences"],
        warnings,
    );
    let compositor_effects = capabilities["compositor_effects"]
        .as_bool()
        .unwrap_or(false);
    let unified_headers = capabilities["native_window_actions"]
        .as_bool()
        .unwrap_or(false);
    if unified_headers
        && !run(
            "swaymsg",
            &[
                "[app_id=\"org.quickshell\" title=\"^(Files.*|System Settings|Calendar|Text Tools|Window \
                    Overview|Quick Look|File Info|Desktop Help|Session Options|Remote Desktop)$\"] border pixel 0",
            ],
        )
    {
        warnings.push("Could not apply unified app headers".into());
    }
    if compositor_effects {
        effects(prefs, warnings);
    }
    for (key, value) in [
        (
            "color-scheme",
            format!("prefer-{}", if mode == "black" { "dark" } else { mode }),
        ),
        (
            "gtk-theme",
            if matches!(mode, "dark" | "black") {
                "WhiteSur-Dark".into()
            } else {
                "WhiteSur-Light".into()
            },
        ),
    ] {
        if !run(
            "gsettings",
            &["set", "org.gnome.desktop.interface", key, &value],
        ) {
            warnings.push(format!("Could not update application {key}"));
        }
    }
}

fn effects(prefs: &Value, warnings: &mut Vec<String>) {
    let commands = vec!["corner_radius 12".into(),"smart_corner_radius disable".into(),"shadows enable".into(),
                "shadows_on_csd enable".into(),"shadow_blur_radius 28".into(),"shadow_color #00000060".into(),
                "shadow_inactive_color #00000030".into(),"shadow_offset 0 6".into(),"blur enable".into(),
                "blur_xray disable".into(),"blur_passes 3".into(),"blur_radius 5".into(),
                format!("animation_duration_ms {}", if prefs["reduceMotion"] == true { "0" } else { "160" }),
                "layer_effects \"lumen-dock\" \"blur enable; blur_ignore_transparent enable; corner_radius 0\"".into(),
                "layer_effects \"lumen-menu\" \"blur enable\"".into(),
                "layer_effects \"lumen-menu-popup\" \"blur enable; blur_ignore_transparent enable\"".into(),
                "layer_effects \"lumen-app-switcher\" \"blur enable; blur_ignore_transparent enable; corner_radius 0\""
                    .into(),
                "layer_effects \"lumen-window-layout\" \"blur enable; blur_ignore_transparent enable; corner_radius 0\""
                    .into(),
                "layer_effects \"lumen-paired-windows\" \"blur enable; blur_ignore_transparent enable; \
                    corner_radius 0\"".into()];
    for command in commands {
        if !run("swaymsg", &[&command]) {
            warnings.push(format!(
                "Could not apply compositor appearance: {}",
                command.split_whitespace().next().unwrap_or("")
            ));
        }
    }
}

#[cfg(test)]
pub(super) use frames::placement_commands;
fn capabilities() -> Value {
    if env::var_os("SWAYSOCK").is_some() {
        Command::new("timeout")
            .args(["3s", "swaymsg", "-t", "get_version", "-r"])
            .output()
            .ok()
            .filter(|result| result.status.success())
            .and_then(|result| serde_json::from_slice(&result.stdout).ok())
            .unwrap_or(Value::Null)
    } else {
        Value::Null
    }
}
