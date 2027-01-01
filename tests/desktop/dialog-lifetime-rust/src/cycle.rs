use super::*;

pub(super) fn start(
    options: &Options,
    (cycle, runtime): (&str, &std::path::Path),
    envs: &mut BTreeMap<String, String>,
    (swaymsg, config): (&std::path::Path, &std::path::Path),
    children: &mut Children,
) -> Result<(usize, PathBuf, PathBuf)> {
    envs.remove("SWAYSOCK");
    envs.remove("WAYLAND_DISPLAY");
    let sway_args = [
        "--unsupported-gpu",
        "-c",
        config.to_str().ok_or("Invalid config")?,
    ];
    let compositor = children.launch(
        &options.sway,
        &sway_args,
        envs,
        &options.output.join(format!("{cycle}-sway.log")),
        false,
    )?;
    let socket = wait("private compositor IPC socket", || {
        first_match(runtime, "sway-ipc")
    })?;
    let wayland = wait("private Wayland socket", || first_wayland(runtime))?;
    envs.insert("SWAYSOCK".into(), socket.display().to_string());
    envs.insert(
        "WAYLAND_DISPLAY".into(),
        wayland
            .file_name()
            .ok_or("Wayland name missing")?
            .to_string_lossy()
            .into_owned(),
    );
    require(
        query(swaymsg, envs, "get_version")?["native_window_relationships"] == true,
        "Native relationship compositor unavailable",
    )?;
    Ok((compositor, socket, wayland))
}

pub(super) fn open_dialog(
    options: &Options,
    cycle: &str,
    envs: &BTreeMap<String, String>,
    swaymsg: &std::path::Path,
    children: &mut Children,
) -> Result<usize> {
    let client = children.launch(
        &options.client,
        &[],
        envs,
        &options.output.join(format!("{cycle}-client.log")),
        true,
    )?;
    wait("four live relationship surfaces", || {
        let count = snapshot(swaymsg, envs)?
            .iter()
            .filter(|node| {
                node["name"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("Relationship "))
            })
            .count();
        Ok((count == 4).then_some(()))
    })?;
    let stdin = children.0[client]
        .stdin
        .as_mut()
        .ok_or("Client input missing")?;
    stdin.write_all(b"modal\n")?;
    stdin.flush()?;
    wait("modal relationship", || {
        let modal = snapshot(swaymsg, envs)?
            .iter()
            .any(|node| node["lumen_relationships"]["modal"] == true);
        Ok(modal.then_some(()))
    })?;
    Ok(client)
}

pub(super) fn shutdown(
    failure: &str,
    options: &Options,
    cycle: &str,
    children: &mut Children,
    Compositor {
        compositor,
        socket,
        wayland,
    }: Compositor<'_>,
) -> Result<()> {
    crate::pinned::Process::pin(children.0[compositor].id())?.send(libc::SIGTERM)?;
    let status = children.wait(compositor, 8)?;
    let socket_remains = socket.exists();
    let wayland_remains = wayland.exists();
    fs::write(
        options.output.join(format!("{cycle}-exit.json")),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"returncode":status.code(),"ipcSocketRemains":socket_remains,
                        "waylandSocketRemains":wayland_remains})
            )?
        ),
    )?;
    require(status.success(), failure)?;
    require(
        !socket_remains
            && !wayland_remains
            && !PathBuf::from(format!("{}.lock", wayland.display())).exists(),
        "Native sockets remained after shutdown",
    )?;
    Ok(())
}

pub(super) fn report(options: &Options, checks: &mut Vec<String>) -> Result<()> {
    fs::write(
        options.output.join("result.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"passed":true,"checks":checks,"scope":"Private headless compositor; live native dialog; real \
                    SIGTERM shutdown and restart; no host session"})
            )?
        ),
    )?;
    println!("PASS clean native dialog-manager shutdown and restart");
    Ok(())
}
