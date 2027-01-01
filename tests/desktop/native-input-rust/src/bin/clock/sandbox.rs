use super::*;

pub(super) fn arguments(o: &Opt, source: &std::path::Path) -> Result<Vec<String>> {
    let launcher = fs::canonicalize(&o.launcher)?;
    let sway = fs::canonicalize(&o.sway)?;
    let pointer = fs::canonicalize(&o.pointer)?;
    let atspi = fs::canonicalize(&o.atspi)?;
    for p in [&launcher, &sway, &pointer, &atspi] {
        ensure(
            s(p).starts_with("/nix/store/"),
            format!("Pinned tool required: {}", p.display()),
        )?
    }
    let revision = String::from_utf8(
        Command::new("git")
            .args(["-C", &s(source), "rev-parse", "HEAD"])
            .output()?
            .stdout,
    )?
    .trim()
    .to_owned();
    let args = vec![
        "--inside".to_owned(),
        "--launcher".into(),
        s(&launcher),
        "--sway".into(),
        s(&sway),
        "--pointer-tool".into(),
        s(&pointer),
        "--at-spi-prefix".into(),
        s(&atspi),
        "--parent-net".into(),
        netns()?,
        "--source-revision".into(),
        revision,
    ];
    Ok(args)
}

pub(super) fn effects(o: &Opt, args: &mut Vec<String>) -> Result<()> {
    if o.effects {
        let egl = fs::canonicalize(o.egl.as_ref().ok_or("Effects EGL vendor required")?)?;
        ensure(
            s(&egl).starts_with("/nix/store/") && egl.is_file(),
            "Pinned Mesa EGL vendor required",
        )?;
        args.extend(["--effects".into(), "--egl-vendor".into(), s(&egl)])
    }
    Ok(())
}

pub(super) fn launch(
    o: &Opt,
    output: &std::path::Path,
    source: &std::path::Path,
    args: Vec<String>,
) -> Result<()> {
    let bin = fs::canonicalize(env::current_exe()?)?;
    ensure(
        s(&bin).starts_with("/nix/store/"),
        "Clock fixture must be Nix packaged",
    )?;
    let mut cmd = Command::new(which("lumen-application-isolation")?);
    cmd.args(["run", "--source", &s(source), "--output", &s(output)]);
    if o.effects {
        cmd.arg("--software-graphics");
    }
    let status = cmd.arg("--").arg(bin).args(args).status()?;
    ensure(
        status.success(),
        format!("Clock isolation failed: {status}"),
    )
}

fn netns() -> Result<String> {
    Ok(fs::read_link("/proc/self/ns/net")?
        .to_string_lossy()
        .into_owned())
}
fn which(name: &str) -> Result<PathBuf> {
    for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let p = dir.join(name);
        if p.is_file() {
            return Ok(p);
        }
    }
    Err(fail(format!("Missing {name}")))
}

pub(super) fn outer(o: Opt) -> Result<()> {
    ensure(!o.output.exists(), "Fresh clock output required")?;
    fs::create_dir_all(&o.output)?;
    let output = fs::canonicalize(&o.output)?;
    let source = fs::canonicalize(&o.source)?;
    let mut args = arguments(&o, &source)?;

    effects(&o, &mut args)?;

    launch(&o, &output, &source, args)
}

pub(super) fn isolation(o: &Opt) -> Result<()> {
    ensure(
        // SAFETY: geteuid takes no arguments and returns the effective UID by value.
        unsafe { libc::geteuid() } != 0,
        "Clock isolation must be non-root",
    )?;
    ensure(
        Some(netns()?) != o.parent_net,
        "Clock network namespace not isolated",
    )?;
    for name in ["dri", "snd", "video0"] {
        ensure(
            !Path::new("/dev").join(name).exists(),
            format!("Host device exposed: {name}"),
        )?
    }
    ensure(
        Path::new("/dev/udmabuf").exists() == o.effects,
        "Software graphics device mismatch",
    )?;
    ensure(
        fs::read_dir("/home")?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .collect::<Vec<_>>()
            == vec![PathBuf::from(env::var("HOME")?)],
        "Home isolation failed",
    )?;
    Ok(())
}

pub(super) fn graphics(o: &Opt, out: &std::path::Path) -> Result<()> {
    if o.effects {
        let dev = fs::metadata("/dev/udmabuf")?;
        ensure(
            dev.file_type().is_char_device(),
            "udmabuf is not a character device",
        )?;
        fs::write(
            out.join("software-device.json"),
            serde_json::to_vec_pretty(
                &json!({"device":"udmabuf","major":libc::major(dev.rdev()),"minor":libc::minor(dev.rdev()),
                        "hardwarePathsAbsent":true,"renderer":"gles2","forceSoftware":true}),
            )?,
        )?
    }
    Ok(())
}
