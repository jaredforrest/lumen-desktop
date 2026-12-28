use super::*;

pub(super) fn paths(o: &Opt) -> Result<(String, PathBuf, PathBuf)> {
    let rev = Command::new("git")
        .args(["-C", string_path(&o.source)?, "rev-parse", "HEAD"])
        .output()?;
    ensure(rev.status.success(), "Git revision unavailable")?;
    let revision = String::from_utf8(rev.stdout)?.trim().to_owned();
    let exe = env::current_exe()?;
    let child_exe = if exe.starts_with(&o.source) {
        Path::new("/source").join(exe.strip_prefix(&o.source)?)
    } else {
        exe
    };
    let boundary = env::split_paths(&env::var_os("PATH").ok_or("PATH missing")?)
        .map(|p| p.join("lumen-application-isolation"))
        .find(|p| p.is_file())
        .ok_or("Isolation launcher unavailable")?;
    Ok((revision, child_exe, boundary))
}

pub(super) fn command(
    o: Opt,
    output: &std::path::Path,
    revision: String,
    child_exe: &std::path::Path,
    boundary: &std::path::Path,
) -> Result<Command> {
    let mut cmd = Command::new(boundary);
    cmd.args(["run", "--source"])
        .arg(&o.source)
        .arg("--output")
        .arg(output);
    if o.effects {
        cmd.arg("--software-graphics");
    }
    cmd.arg("--private-pty")
        .arg("--")
        .arg(child_exe)
        .arg("--inside");
    for (k, v) in [
        ("--source", o.source.display().to_string()),
        ("--launcher", o.launcher.display().to_string()),
        ("--sway", o.sway.display().to_string()),
        ("--pointer", o.pointer.display().to_string()),
        ("--output", "/artifacts/result".into()),
        ("--source-revision", revision),
        (
            "--parent-net",
            fs::read_link("/proc/self/ns/net")?.display().to_string(),
        ),
    ] {
        cmd.arg(k).arg(v);
    }
    if o.rapid {
        cmd.arg("--rapid");
    }
    if o.effects {
        cmd.arg("--effects")
            .arg("--egl-vendor")
            .arg(o.egl_vendor.ok_or("EGL vendor absent")?);
    }
    Ok(cmd)
}

fn installed(p: &Path) -> Result<PathBuf> {
    let p = p.canonicalize()?;
    ensure(
        p.starts_with("/nix/store") && p.is_file(),
        "Pinned immutable fixture tool required",
    )?;
    Ok(p)
}
pub(super) fn outer(mut o: Opt) -> Result<()> {
    let output = if o.output.is_absolute() {
        o.output.clone()
    } else {
        env::current_dir()?.join(&o.output)
    };
    fs::create_dir(&output)?;
    fs::set_permissions(&output, fs::Permissions::from_mode(0o700))?;
    o.launcher = installed(&o.launcher)?;
    o.sway = installed(&o.sway)?;
    o.pointer = installed(&o.pointer)?;
    if o.effects {
        o.egl_vendor = Some(installed(
            o.egl_vendor
                .as_ref()
                .ok_or("Pinned software EGL vendor required")?,
        )?)
    }
    let (revision, child_exe, boundary) = paths(&o)?;

    let mut cmd = command(o, &output, revision, &child_exe, &boundary)?;

    let status = cmd.status()?;
    ensure(
        status.success(),
        format!("Preferred Zoom fixture failed: {status}"),
    )
}
