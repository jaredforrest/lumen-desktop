use super::*;
pub fn target(f: &mut Harness) -> Result<()> {
    let local_display = f
        .env
        .get("WAYLAND_DISPLAY")
        .cloned()
        .ok_or("Local display")?;
    if f.o.protocol == "vnc" && f.o.viewer_workflow() {
        wayland(f)?;
    }
    if f.o.protocol == "rdp" || f.o.legacy_clipboard_workflow() {
        x11(f)?;
    }
    launch_target(f)?;
    if f.o.protocol == "rdp" || f.o.legacy_clipboard_workflow() || f.remote_display.is_some() {
        wait("independent remote target", || Ok(f.target().ok()))?;
        f.env.insert("GDK_BACKEND".into(), "wayland".into());
        if f.remote_ipc.is_some() {
            focus_remote(f)?;
        }
    } else {
        wait_local(f)?;
    }
    f.env.insert("WAYLAND_DISPLAY".into(), local_display);
    Ok(())
}
fn wayland(f: &mut Harness) -> Result<()> {
    let runtime = PathBuf::from(f.env.get("XDG_RUNTIME_DIR").ok_or("Runtime")?);
    let existing = fs::read_dir(&runtime)?
        .flatten()
        .map(|entry| entry.file_name())
        .collect::<Vec<_>>();
    let config = f.out.join("remote-sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x720 position 0 0\nseat seat0 fallback true\nxwayland \
            disable\nfocus_follows_mouse no\nfor_window [app_id=\"org.lumen.RemoteTarget\"] move to output HEADLESS-1, \
            fullscreen enable\n",
    )?;
    let local_outputs = f.env.insert("WLR_HEADLESS_OUTPUTS".into(), "1".into());
    let launched = f.launch_s(
        f.o.tool("sway"),
        &["--unsupported-gpu", "-c", &s(&config)],
        "remote-sway.log",
    );
    if let Some(outputs) = local_outputs {
        f.env.insert("WLR_HEADLESS_OUTPUTS".into(), outputs);
    } else {
        f.env.remove("WLR_HEADLESS_OUTPUTS");
    }
    launched?;
    detect_display(f, &runtime, &existing)?;
    Ok(())
}
fn detect_display(f: &mut Harness, runtime: &Path, existing: &[OsString]) -> Result<()> {
    f.remote_ipc = Some(wait("independent remote IPC socket", || {
        Ok(fs::read_dir(&runtime)?
            .flatten()
            .find(|entry| {
                !existing.contains(&entry.file_name())
                    && entry.file_name().to_string_lossy().starts_with("sway-ipc")
            })
            .map(|entry| entry.path()))
    })?);
    let remote = wait("independent remote Wayland socket", || {
        Ok(fs::read_dir(&runtime)?
            .flatten()
            .map(|entry| entry.file_name())
            .find(|name| {
                !existing.contains(name)
                    && name.to_string_lossy().starts_with("wayland-")
                    && !name.to_string_lossy().ends_with(".lock")
            }))
    })?;
    let remote = remote.to_str().ok_or("Remote display name")?.to_owned();
    f.remote_display = Some(remote.clone());
    f.env.insert("WAYLAND_DISPLAY".into(), remote);
    Ok(())
}
mod x11;
use x11::*;
fn launch_target(f: &mut Harness) -> Result<()> {
    let target = env::current_exe()?
        .parent()
        .ok_or("Fixture bin directory")?
        .join("lumen-remote-target");
    if f.o.scenario == "text-clipboard" || f.o.legacy_clipboard_workflow() {
        let seed = f.private.join("remote-text.txt");
        fs::write(&seed, REMOTE_TEXT)?;
        f.launch_s(
            target,
            &["--multiline", "--seed-file", &s(&seed)],
            "target.log",
        )?;
    } else {
        f.launch_s(target, &[], "target.log")?;
    }
    Ok(())
}
fn focus_remote(f: &mut Harness) -> Result<()> {
    let node = wait("independent remote window mapping", || {
        Ok(nodes(&f.remote_command(&["-r", "-t", "get_tree"])?)
            .into_iter()
            .find(|node| node["app_id"] == "org.lumen.RemoteTarget"))
    })?;
    let id = node["id"].as_u64().ok_or("Remote window identity")?;
    f.remote_command(&[&format!("[con_id={id}] focus")])?;
    let seats = f.remote_command(&["-r", "-t", "get_seats"])?;
    ensure(
        seats
            .as_array()
            .ok_or("Remote seats")?
            .iter()
            .any(|seat| seat["name"] == "seat0" && seat["focus"] == id),
        "Independent target lacks remote seat focus",
    )?;
    save(
        &f.out.join("remote-initial-tree.json"),
        &f.remote_command(&["-r", "-t", "get_tree"])?,
    )?;
    save(&f.out.join("remote-initial-seats.json"), &seats)?;
    Ok(())
}
fn rules(xkb: &Path) -> Result<()> {
    let mut rules = String::new();
    for (lhs, rhs) in [
        ("model", "keycodes"),
        ("model", "types"),
        ("model", "compat"),
        ("layout", "symbols"),
        ("model", "geometry"),
    ] {
        rules.push_str(&format!("! {lhs} = {rhs}\n  * = fixture\n"));
    }
    for name in ["base", "evdev"] {
        fs::write(xkb.join("rules").join(name), &rules)?;
    }
    Ok(())
}
fn wait_local(f: &mut Harness) -> Result<()> {
    wait("actual target window", || {
        Ok(nodes(&f.tree()?)
            .into_iter()
            .find(|node| node["app_id"] == "org.lumen.RemoteTarget"))
    })?;
    Ok(())
}
