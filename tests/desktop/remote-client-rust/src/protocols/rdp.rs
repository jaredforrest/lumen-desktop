use super::*;
fn rdp_start(f: &mut Harness, sam: &Path, log: &str) -> Result<usize> {
    let index = f.launch(
        f.o.tool("rdp").join("bin/freerdp-shadow-cli"),
        &args(&[
            "/port:3395".into(),
            "/bind-address:127.0.0.1".into(),
            format!("/sam-file:{}", sam.display()),
            "/sec:nla".into(),
        ]),
        log,
    )?;
    pause(500);
    ensure(
        f.children[index].try_wait()?.is_none(),
        "Actual RDP server failed",
    )?;
    Ok(index)
}
pub(super) fn rdp(f: &mut Harness) -> Result<()> {
    if f.o.viewer_workflow() {
        return rdp_clipboard(f);
    }
    let (wrong, server, sam_file) = start(f)?;
    if wrong {
        let warning = negative_identity(f, "Accept certificate?")?;
        return save(
            &f.out.join("acceptance.json"),
            &json!({"protocol":"RDP","scenario":f.o.scenario,"passed":true,"actualProvider":"Remmina",
                    "actualServer":"FreeRDP shadow","authenticated":false,"trustedCA":true,"wrongDNSIdentity":true,
                    "certificateApprovalRequired":true,"warning":warning}),
        );
    }
    credential(f)?;
    if f.o.scenario == "wrong-password" {
        return wrong_password(f);
    }
    wait("actual NLA connection", || {
        Ok(f.log("remmina.log")
            .contains("Connect signal emitted")
            .then_some(()))
    })?;
    let original = f.safe_target()?;
    if f.o.viewer_workflow() {
        return viewer_workflow(f);
    }
    let pixels = interrupt(f, server)?;
    return reconnect(f, &sam_file, &original, pixels);
}
fn start(f: &mut Harness) -> Result<(bool, usize, PathBuf)> {
    let sam_file = credentials(f)?;
    let cert_dir =
        PathBuf::from(f.env.get("XDG_CONFIG_HOME").ok_or("Private config")?).join("freerdp/shadow");
    fs::create_dir_all(&cert_dir)?;
    let wrong = f.o.scenario == "wrong-identity";
    let ca = f.certificate(
        &cert_dir.join("shadow.crt"),
        &cert_dir.join("shadow.key"),
        if wrong { "other.invalid" } else { "localhost" },
        if wrong {
            "DNS:other.invalid"
        } else {
            "DNS:localhost,IP:127.0.0.1"
        },
    )?;
    let trust = cert_dir
        .parent()
        .ok_or("Certificate directory")?
        .join("certs");
    fs::create_dir(&trust)?;
    fs::copy(ca, trust.join("fixture-ca.pem"))?;
    f.quiet(f.o.tool("tls").join("bin/openssl"), &["rehash", &s(&trust)])?;
    let server = rdp_start(f, &sam_file, "rdp-server.log")?;
    fs::write(
        &f.profile,
        "[remmina]\nname=Disposable RDP\nprotocol=RDP\nserver=localhost:3395\nusername=fixture\nsecurity=nla\ncolordepth=32\nsound=off\nmicrophone=0\nresolution_mode=0\nresolution_width=1280\nresolution_height=720\nscale=1\nviewmode=1\ncert_ignore=0\n",
    )?;
    f.connect()?;
    Ok((wrong, server, sam_file))
}
fn credential(f: &mut Harness) -> Result<()> {
    let row = wait("protected NLA credential entry", || {
        Ok(f.semantics()?
            .into_iter()
            .find(|row| row["role"] == "password text"))
    })?;
    ensure(
        !f.semantics()?.iter().any(|row| {
            row["name"]
                .as_str()
                .unwrap_or("")
                .contains("Accept certificate?")
        }),
        "Valid trusted peer requested certificate override",
    )?;
    f.focus(&row)?;
    let password = if f.o.scenario != "wrong-password" {
        f.password.clone()
    } else {
        "Deliberately-wrong-fixture-password".into()
    };
    f.password(&password)?;
    Ok(())
}
fn wrong_password(f: &mut Harness) -> Result<()> {
    wait("actual NLA bad credential rejection", || {
        Ok((f.log("rdp-server.log").contains("STATUS_LOGON_FAILURE")
            || f.log("remmina.log").contains("ERRCONNECT_LOGON_FAILURE"))
        .then_some(()))
    })?;
    ensure(
        !f.log("remmina.log").contains("Connect signal emitted"),
        "Wrong NLA password authenticated",
    )?;
    return save(
        &f.out.join("acceptance.json"),
        &json!({"protocol":"RDP","scenario":f.o.scenario,"passed":true,"actualProvider":"Remmina",
                "actualServer":"FreeRDP shadow","authenticated":false,"nlaWrongPasswordRejected":true}),
    );
}
fn interrupt(f: &mut Harness, server: usize) -> Result<Value> {
    pause(400);
    f.capture("authenticated.png")?;
    let pixels = f.pixels("authenticated.png")?;
    let offset = f.log("remmina.log").len();
    f.stop(server)?;
    wait("actual RDP transport loss", || {
        let log = f.log("remmina.log");
        Ok([
            "BIO_read",
            "transport_read_layer",
            "ERRCONNECT",
            "disconnected",
            "Connection reset",
        ]
        .iter()
        .any(|marker| log.get(offset..).unwrap_or("").contains(marker))
        .then_some(()))
    })?;
    let state = f.semantics()?;
    save(&f.out.join("network-loss-semantics.json"), &json!(state))?;
    f.client_stop()?;
    Ok(pixels)
}
fn reconnect(f: &mut Harness, sam_file: &Path, original: &Value, pixels: Value) -> Result<()> {
    rdp_start(f, &sam_file, "rdp-server-restarted.log")?;
    f.connect()?;
    let client_log = f.logs.last().ok_or("Client log")?.clone();
    reconnect_password(f, &client_log, "Connect signal emitted")?;
    ensure(
        !f.semantics()?.iter().any(|row| {
            row["name"]
                .as_str()
                .unwrap_or("")
                .contains("Accept certificate?")
        }),
        "Reconnect requested certificate bypass",
    )?;
    let final_target = f.safe_target()?;
    ensure(
        original["pid"] == final_target["pid"] && original["text"] == final_target["text"],
        "Remote target identity changed",
    )?;
    pause(400);
    f.capture("reconnected.png")?;
    f.pixels("reconnected.png")?;
    save(
        &f.out.join("acceptance.json"),
        &json!({"protocol":"RDP","scenario":f.o.scenario,"passed":true,"actualProvider":"Remmina",
                "actualServer":"FreeRDP shadow","windowsOS":false,"authenticated":true,"security":"NLA",
                "trustedCA":true,"certificateOverride":false,"nondefaultPort":3395,"palettePixels":pixels,
                "transportLossObserved":true,"reconnect":"manual same-profile client restart",
                "serverCertificateUnchanged":true,"remoteTargetIdentityRetained":true}),
    )
}
fn credentials(f: &mut Harness) -> Result<PathBuf> {
    let sam = f.call(
        f.o.tool("rdp").join("bin/winpr-hash"),
        &["-u", "fixture", "-p", &f.password, "-f", "sam"],
    )?;
    f.guard.add(sam.clone())?;
    let sam_file = f.private.join("SAM");
    fs::write(&sam_file, format!("{sam}\n"))?;
    fs::set_permissions(&sam_file, fs::Permissions::from_mode(0o600))?;
    Ok(sam_file)
}
