use super::*;
pub(super) fn rdp_clipboard(f: &mut Harness) -> Result<()> {
    let (config, cert, key, uid) = config(f)?;
    backend(f)?;
    let socket = channel(f, uid)?;
    server(f, &config, &cert, &key, &socket)?;
    fs::write(
        &f.profile,
        "[remmina]\nname=Disposable RDP clipboard\nprotocol=RDP\nserver=localhost:3395\nusername=fixture\nsecurity=tls\ncolordepth=32\nsound=off\nmicrophone=0\ndisableclipboard=0\nresolution_mode=0\nresolution_width=1280\nresolution_height=720\nviewmode=1\ncert_ignore=0\ndisablepasswordstoring=1\n",
    )?;
    f.connect()?;
    let password = f.password.clone();
    f.password(&password)?;
    wait("real clipboard-capable RDP session", || {
        Ok(f.log("remmina.log")
            .contains("Connect signal emitted")
            .then_some(()))
    })?;
    wait("actual authenticated RDP backend", || {
        Ok(f.log("xrdp-provider.log")
            .contains("VNC connection complete, connected ok")
            .then_some(()))
    })?;
    viewer_workflow(f)
}
fn config(f: &mut Harness) -> Result<(PathBuf, PathBuf, PathBuf, libc::uid_t)> {
    let config = directory(f)?;
    let uid = unsafe { libc::getuid() };
    fs::create_dir_all(format!("/var/run/xrdp/{uid}"))?;
    fs::create_dir_all(format!("/run/xrdp/{uid}"))?;
    let cert = f.private.join("xrdp.crt");
    let key = f.private.join("xrdp.key");
    let ca = f.certificate(&cert, &key, "localhost", "DNS:localhost,IP:127.0.0.1")?;
    let trust =
        PathBuf::from(f.env.get("XDG_CONFIG_HOME").ok_or("Private config")?).join("freerdp/certs");
    fs::create_dir_all(&trust)?;
    fs::copy(ca, trust.join("fixture-ca.pem"))?;
    f.quiet(f.o.tool("tls").join("bin/openssl"), &["rehash", &s(&trust)])?;
    Ok((config, cert, key, uid))
}
fn backend(f: &mut Harness) -> Result<()> {
    let vnc_password = f.private.join("x11vnc-password");
    f.quiet(
        f.o.tool("x11vnc").join("bin/x11vnc"),
        &["-storepasswd", &f.password, &s(&vnc_password)],
    )?;
    f.launch_s(
        f.o.tool("x11vnc").join("bin/x11vnc"),
        &[
            "-display",
            "127.0.0.1:55",
            "-rfbport",
            "5906",
            "-listen",
            "127.0.0.1",
            "-rfbauth",
            &s(&vnc_password),
            "-forever",
            "-shared",
            "-noxdamage",
            "-noshm",
        ],
        "x11vnc.log",
    )?;
    wait("private authenticated X11 VNC backend", || {
        Ok(
            TcpStream::connect_timeout(&"127.0.0.1:5906".parse()?, Duration::from_millis(100))
                .ok()
                .map(|_| ()),
        )
    })?;
    Ok(())
}
fn channel(f: &mut Harness, uid: libc::uid_t) -> Result<PathBuf> {
    f.env.insert("CHANSRV_LOG_PATH".into(), s(&f.out));
    f.launch_s(
        f.o.tool("xrdp").join("bin/xrdp-chansrv"),
        &[],
        "xrdp-chansrv.log",
    )?;
    let socket = wait("actual clipboard channel server", || {
        Ok([
            format!("/var/run/xrdp/{uid}/xrdp_chansrv_socket_55"),
            format!("/run/xrdp/{uid}/xrdp_chansrv_socket_55"),
        ]
        .into_iter()
        .map(PathBuf::from)
        .find(|path| path.exists()))
    })?;
    Ok(socket)
}
fn server(f: &mut Harness, config: &Path, cert: &Path, key: &Path, socket: &Path) -> Result<()> {
    let rsa = config.join("rsakeys.ini");
    f.quiet(
        f.o.tool("xrdp").join("bin/xrdp-keygen"),
        &["xrdp", &s(&rsa)],
    )?;
    let ini = config.join("xrdp.ini");
    fs::write(
        &ini,
        format!(
            "[Globals]\nini_version=1\nfork=true\nport=tcp://127.0.0.1:3395\nautorun=fixture\nsecurity_layer=tls\ncrypt_level=high\ncertificate={}\nkey_file={}\nrsakeys_ini={}\nallow_channels=true\nmax_bpp=32\n[Logging]\nLogFile={}\nLogLevel=DEBUG\nEnableSyslog=false\n[Channels]\ncliprdr=true\nrdpdr=false\nrdpsnd=false\ndrdynvc=false\nrail=false\n[fixture]\nname=Disposable clipboard session\nlib={}\nip=127.0.0.1\nport=5906\nusername=fixture\npassword=ask\nchansrvport={}\n",
            cert.display(),
            key.display(),
            rsa.display(),
            f.out.join("xrdp-provider.log").display(),
            "libvnc.so",
            socket.display()
        ),
    )?;
    f.launch_s(
        f.o.tool("xrdp").join("bin/xrdp"),
        &["--nodaemon", "--config", &s(&ini)],
        "xrdp.log",
    )?;
    wait("actual RDP clipboard server", || {
        Ok(
            TcpStream::connect_timeout(&"127.0.0.1:3395".parse()?, Duration::from_millis(100))
                .ok()
                .map(|_| ()),
        )
    })?;
    Ok(())
}
fn directory(f: &mut Harness) -> Result<PathBuf> {
    let config = PathBuf::from("/run/fixture/xrdp");
    fs::create_dir_all(&config)?;
    let upstream_config = f.o.tool("xrdp").join("etc/xrdp");
    for entry in fs::read_dir(upstream_config)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            let copy = config.join(entry.file_name());
            fs::copy(entry.path(), &copy)?;
            fs::set_permissions(copy, fs::Permissions::from_mode(0o600))?;
        }
    }
    let sesman = config.join("sesman.ini");
    fs::write(
        &sesman,
        fs::read_to_string(&sesman)?.replace("#EnableFuseMount=false", "EnableFuseMount=false"),
    )?;
    Ok(config)
}
