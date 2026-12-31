use super::*;
fn vnc_start(f: &mut Harness, settings: &Path, control: &Path, log: &str) -> Result<usize> {
    let local_display = f
        .env
        .get("WAYLAND_DISPLAY")
        .cloned()
        .ok_or("Local display")?;
    let independent = f.remote_display.is_some();
    if let Some(display) = &f.remote_display {
        f.env.insert("WAYLAND_DISPLAY".into(), display.clone());
    }
    let result = f.launch_s(
        f.o.tool("wayvnc").join("bin/wayvnc"),
        &[
            "--log-level",
            "info",
            "--config",
            &s(settings),
            "--output",
            if independent {
                "HEADLESS-1"
            } else {
                "HEADLESS-2"
            },
            "--seat",
            if independent { "seat0" } else { "remote" },
            "--socket",
            &s(control),
            "127.0.0.1",
        ],
        log,
    );
    f.env.insert("WAYLAND_DISPLAY".into(), local_display);
    let index = result?;
    wait("actual encrypted VNC server", || {
        Ok(control.exists().then_some(()))
    })?;
    Ok(index)
}
pub(super) fn vnc(f: &mut Harness) -> Result<()> {
    if f.o.legacy_clipboard_workflow() {
        return legacy_clipboard(f);
    }
    let (settings, control, server) = start(f)?;
    if f.o.scenario == "wrong-identity" {
        return wrong_identity(f);
    }
    let password = if f.o.scenario != "wrong-password" {
        f.password.clone()
    } else {
        "Deliberately-wrong-fixture-password".into()
    };
    f.password(&password)?;
    if f.o.scenario == "wrong-password" {
        return wrong_password(f);
    }
    wait("real VNC server authentication", || {
        Ok(f.log("wayvnc.log")
            .contains("User \"fixture\" authenticated")
            .then_some(()))
    })?;
    let original = f.safe_target()?;
    if f.o.viewer_workflow() {
        return viewer_workflow(f);
    }
    let pixels = interrupt(f, server)?;
    return reconnect(f, &settings, &control, &original, pixels);
}
fn start(f: &mut Harness) -> Result<(PathBuf, PathBuf, usize)> {
    let cert = f.private.join("server.crt");
    let key = f.private.join("server.key");
    let expected_ip = if f.o.scenario == "wrong-identity" {
        "127.0.0.2"
    } else {
        "127.0.0.1"
    };
    let ca = f.certificate(
        &cert,
        &key,
        "localhost",
        &format!("DNS:localhost,IP:{expected_ip}"),
    )?;
    let settings = f.private.join("wayvnc.conf");
    fs::write(
        &settings,
        format!(
            "address=127.0.0.1\nport=5905\nenable_auth=true\nusername=fixture\npassword={}\nprivate_key_file={}\ncertificate_file={}\n",
            f.password,
            key.display(),
            cert.display()
        ),
    )?;
    fs::set_permissions(&settings, fs::Permissions::from_mode(0o600))?;
    let control = PathBuf::from("/run/fixture/remote-vnc");
    let server = vnc_start(f, &settings, &control, "wayvnc.log")?;
    fs::write(
        &f.profile,
        format!(
            "[remmina]\nname=Disposable VNC\nprotocol=VNC\nserver=127.0.0.1:5905\nusername=fixture\ncacert={}\ndisablepasswordstoring=1\ncolordepth=32\nquality=9\nscale=1\nviewmode=1\ndisableclipboard=0\n",
            ca.display()
        ),
    )?;
    f.connect()?;
    Ok((settings, control, server))
}
fn wrong_identity(f: &mut Harness) -> Result<()> {
    let rejection = negative_identity(f, "Could not authenticate")?;
    ensure(
        !f.log("wayvnc.log").contains("authenticated"),
        "Wrong IP SAN authenticated",
    )?;
    return save(
        &f.out.join("acceptance.json"),
        &json!({"protocol":"VNC","scenario":f.o.scenario,"passed":true,"actualProvider":"Remmina",
                "actualServer":"WayVNC","trustedCA":true,"wrongIPSAN":true,"credentialPrompt":false,
                "rejection":rejection}),
    );
}
fn wrong_password(f: &mut Harness) -> Result<()> {
    wait("real server rejects password", || {
        Ok(f.log("wayvnc.log")
            .contains("Invalid username or password")
            .then_some(()))
    })?;
    ensure(
        !f.log("wayvnc.log").contains("authenticated"),
        "Wrong credential authenticated",
    )?;
    return save(
        &f.out.join("acceptance.json"),
        &json!({"protocol":"VNC","scenario":f.o.scenario,"passed":true,"actualProvider":"Remmina",
                "actualServer":"WayVNC","authenticated":false}),
    );
}
fn interrupt(f: &mut Harness, server: usize) -> Result<Value> {
    pause(400);
    f.capture("authenticated.png")?;
    let pixels = f.pixels("authenticated.png")?;
    f.stop(server)?;
    wait("actual VNC transport loss", || {
        Ok((f
            .log("remmina.log")
            .contains("VNC server closed connection")
            || f.log("remmina.log").to_lowercase().contains("disconnected"))
        .then_some(()))
    })?;
    let semantics = f.semantics()?;
    save(
        &f.out.join("network-loss-semantics.json"),
        &json!(semantics),
    )?;
    f.client_stop()?;
    Ok(pixels)
}
fn reconnect(
    f: &mut Harness,
    settings: &Path,
    control: &Path,
    original: &Value,
    pixels: Value,
) -> Result<()> {
    let _ = fs::remove_file(&control);
    vnc_start(f, &settings, &control, "wayvnc-restarted.log")?;
    f.connect()?;
    reconnect_password(f, "wayvnc-restarted.log", "User \"fixture\" authenticated")?;
    let final_target = f.safe_target()?;
    ensure(
        original["pid"] == final_target["pid"] && original["text"] == final_target["text"],
        "Remote target changed during reconnect",
    )?;
    pause(400);
    f.capture("reconnected.png")?;
    f.pixels("reconnected.png")?;
    save(
        &f.out.join("acceptance.json"),
        &json!({"protocol":"VNC","scenario":f.o.scenario,"passed":true,"actualProvider":"Remmina",
                "actualServer":"WayVNC","authenticated":true,"numericIPVerified":true,"trustedCA":true,
                "palettePixels":pixels,"transportLossObserved":true,"reconnect":"manual same-profile client restart",
                "serverCertificateUnchanged":true,"remoteTargetIdentityRetained":true}),
    )
}
