use super::*;
pub(super) fn appearance(session: &Session, dark: bool) -> Result<()> {
    let palette = if dark {
        json!({"background":"#28282b","surface":"#343437","field":"#1e1e21","text":"#f5f5f7","muted":"#aeaeb5",
                "border":"#55555b","hover":"#45454b","accent":"#0a84ff","selectedText":"#ffffff"})
    } else {
        json!({"background":"#f2f2f4","surface":"#ffffff","field":"#e5e5e8","text":"#202023","muted":"#6b6b70",
                "border":"#c8c8ce","hover":"#dedee3","accent":"#007aff","selectedText":"#ffffff"})
    };
    fs::write(
        session.output.join("appearance.json"),
        serde_json::to_vec(
            &json!({"font":"Interlude Variable","palette":palette,"preferences":{}}),
        )?,
    )?;
    Ok(())
}

fn launch_sway(args: &Args, session: &mut Session) -> Result<()> {
    let config = session.output.join("sway.conf");
    let extra = match args.mode {
        Mode::Window => {
            "for_window [title=\"Calendar\"] floating enable, border none, move position center\n"
        }
        Mode::Popover => "for_window [app_id=\"org.quickshell\"] floating enable, border none\n",
        Mode::Toggle => "",
        Mode::Card => "",
    };
    let resolution = if matches!(args.mode, Mode::Popover) {
        "900x1000"
    } else {
        "1280x900"
    };
    fs::write(
        &config,
        format!("output HEADLESS-1 resolution {resolution}\nxwayland disable\n{extra}"),
    )?;
    if matches!(args.mode, Mode::Popover) {
        session.launch(
            "sway",
            &["--unsupported-gpu", "-c", config.to_str().unwrap()],
            "sway",
        )?;
    } else {
        session.launch("sway", &["-c", config.to_str().unwrap()], "sway")?;
    }
    Ok(())
}
fn discover_sockets(session: &mut Session) -> Result<()> {
    let runtime = session.runtime.clone();
    session.wait("Sway socket", || {
        fs::read_dir(&runtime).ok().is_some_and(|entries| {
            entries
                .flatten()
                .any(|item| item.file_name().to_string_lossy().starts_with("sway-ipc"))
        })
    })?;
    let entries = fs::read_dir(&runtime)?
        .flatten()
        .map(|entry| entry.file_name())
        .collect::<Vec<_>>();
    let sway = entries
        .iter()
        .find(|name| name.to_string_lossy().starts_with("sway-ipc"))
        .ok_or("Sway socket missing")?;
    let wayland = entries
        .iter()
        .find(|name| {
            name.to_string_lossy().starts_with("wayland-")
                && !name.to_string_lossy().ends_with(".lock")
        })
        .ok_or("Wayland socket missing")?;
    session
        .env
        .push(("SWAYSOCK".into(), runtime.join(sway).into()));
    session
        .env
        .push(("WAYLAND_DISPLAY".into(), wayland.clone()));
    Ok(())
}
pub(super) fn setup(args: &Args) -> Result<Session> {
    let mut session = Session::new(args)?;
    appearance(&session, false)?;
    launch_sway(args, &mut session)?;
    discover_sockets(&mut session)?;
    let ui = session.ui.to_string_lossy().into_owned();
    if matches!(args.mode, Mode::Popover) {
        return Ok(session);
    }
    session.launch("quickshell", &["-p", &ui], "shell")?;
    session.wait("Calendar load", || {
        session
            .state()
            .ok()
            .and_then(|state| state["loaded"].as_bool())
            .unwrap_or(false)
    })?;
    Ok(session)
}

pub(super) fn check_log(session: &Session, window: bool) -> Result<()> {
    let log = fs::read_to_string(session.output.join("shell.log"))?;
    let mut bad = vec![
        "Failed to load configuration",
        "ReferenceError:",
        "TypeError:",
        "Binding loop",
        "Cannot assign [undefined]",
    ];
    if window {
        bad.push("Error: left-hand");
    }
    for term in bad {
        if log.contains(term) {
            return Err(format!("shell log contains {term}").into());
        }
    }
    Ok(())
}
