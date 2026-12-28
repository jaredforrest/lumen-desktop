use super::*;

pub(super) fn paths(o: &Options) -> Result<(PathBuf, PathBuf)> {
    let source = fs::canonicalize(&o.source)?;
    ensure(
        source
            .join("res/lumen-desktop/shell/CaptureState.qml")
            .exists(),
        "Source checkout missing capture assets",
    )?;
    let output = o.output.clone();
    ensure(!output.exists(), "Fresh capture output required")?;
    fs::create_dir_all(&output)?;
    let output = fs::canonicalize(output)?;
    Ok((source, output))
}

pub(super) fn tools(o: &Options) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf, PathBuf, PathBuf)> {
    let launcher = fs::canonicalize(&o.launcher)?;
    let sway = fs::canonicalize(&o.sway)?;
    let pointer = fs::canonicalize(&o.pointer)?;
    let pipewire = fs::canonicalize(&o.pipewire)?;
    let shim = fs::canonicalize(&o.shim)?;
    let atspi = fs::canonicalize(&o.atspi)?;
    for path in [&launcher, &sway, &pointer, &pipewire, &shim, &atspi] {
        ensure(
            s(path).starts_with("/nix/store/"),
            format!("Unpinned tool {}", path.display()),
        )?;
    }
    for name in ["pipewire", "pw-dump", "pw-cli", "pw-link"] {
        ensure(
            o.pipewire.join(name).exists(),
            format!("Missing PipeWire {name}"),
        )?;
    }
    Ok((launcher, sway, pointer, pipewire, shim, atspi))
}

pub(super) fn provenance(source: &std::path::Path) -> Result<(String, String)> {
    let revision = Command::new("git")
        .args(["-C", &s(source), "rev-parse", "HEAD"])
        .output()?;
    ensure(revision.status.success(), "Cannot read source revision")?;
    let revision = String::from_utf8(revision.stdout)?.trim().to_owned();
    let parent_net = s(&fs::read_link("/proc/self/ns/net")?);
    Ok((revision, parent_net))
}

pub(super) fn outer(o: &Options) -> Result<()> {
    let (source, output) = paths(o)?;
    let (launcher, sway, pointer, pipewire, shim, atspi) = tools(o)?;
    let binary = fs::canonicalize(env::current_exe()?)?;
    ensure(
        s(&binary).starts_with("/nix/store/"),
        "Capture fixture must be Nix packaged",
    )?;
    let mut cmd = Command::new("lumen-application-isolation");
    cmd.args(["run", "--source", &s(&source), "--output", &s(&output)]);
    if o.effects {
        cmd.arg("--software-graphics");
    }
    let (revision, parent_net) = provenance(&source)?;
    cmd.arg("--").arg(binary).args([
        "--inside",
        "--launcher",
        &s(&launcher),
        "--sway",
        &s(&sway),
        "--pointer-tool",
        &s(&pointer),
        "--pipewire",
        &s(&pipewire),
        "--capture-shim",
        &s(&shim),
        "--at-spi-prefix",
        &s(&atspi),
        "--source",
        "/source",
        "--output",
        "/artifacts",
        "--parent-net",
        &parent_net,
        "--source-revision",
        &revision,
    ]);
    if o.effects {
        cmd.arg("--effects");
    }
    if o.effects {
        let egl = fs::canonicalize(
            o.egl
                .as_ref()
                .ok_or("Pinned software EGL vendor required")?,
        )?;
        ensure(
            s(&egl).starts_with("/nix/store/"),
            "Software EGL vendor is not pinned",
        )?;
        cmd.args(["--egl-vendor", &s(&egl)]);
    }
    ensure(cmd.status()?.success(), "Isolated capture fixture failed")
}
