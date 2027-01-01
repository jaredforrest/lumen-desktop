use super::*;

fn args_for(options: &Options, run: bool) -> Vec<String> {
    let mut args = vec![
        "--sway".into(),
        options.sway.display().to_string(),
        "--client".into(),
        options.client.display().to_string(),
        "--keyboard".into(),
        options.keyboard.display().to_string(),
        "--xwayland".into(),
        options.xwayland.display().to_string(),
        "--output".into(),
        options.output.display().to_string(),
    ];
    if let Some(path) = &options.egl_vendor {
        args.extend(["--egl-vendor".into(), path.display().to_string()]);
    }
    if let Some(net) = &options.parent_net {
        args.extend(["--parent-net".into(), net.clone()]);
    }
    if let Some(revision) = &options.revision {
        args.extend(["--revision".into(), revision.clone()]);
    }
    if options.effects {
        args.push("--effects".into());
    }
    if options.without_xres {
        args.push("--without-xres".into());
    }
    if options.projection {
        args.push("--projection".into());
    }
    if options.projection_groups {
        args.push("--projection-groups".into());
    }
    if options.transfer {
        args.push("--transfer".into());
    }
    args.push("--inside".into());
    if run {
        args.push("--run".into());
    }
    args
}
pub(super) fn outer(options: &mut Options) -> Result<()> {
    let (repo, output) = fresh_output(options)?;

    pin(options, &repo, &output)?;

    launch(options, &repo, &output)
}
fn private_boundary(options: &Options) -> Result<()> {
    require(
        // SAFETY: getuid takes no arguments and returns the real UID used to reject privileged runs.
        unsafe { libc::getuid() } != 0,
        "Private fixture must not run as root",
    )?;
    require(
        env::var("HOME")? == "/home/fixture",
        "Private home required",
    )?;
    require(
        fs::read_link("/proc/self/ns/net")?.to_string_lossy()
            != options
                .parent_net
                .as_deref()
                .ok_or("Parent network identity required")?,
        "Network namespace was not private",
    )?;
    for name in ["dri", "snd", "video0"] {
        require(
            !Path::new("/dev").join(name).exists(),
            format!("Host hardware entered fixture: {name}"),
        )?;
    }
    require(
        Path::new("/dev/udmabuf").exists() == options.effects,
        "Software allocator policy differs",
    )?;
    Ok(())
}
pub(super) fn inner(options: &Options) -> Result<()> {
    private_boundary(options)?;
    let config = Path::new("/artifacts/bus.conf");
    fs::write(
        &config,
        "<busconfig><type>session</type><listen>unix:tmpdir=/run/fixture</listen><policy context=\"default\"><allow \
            own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
    )?;
    let status = Command::new(program("timeout")?)
        .arg("110s")
        .arg(program("dbus-run-session")?)
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .args(args_for(options, true))
        .status()?;
    require(
        status.success(),
        format!("Private Xwayland session exited {status}"),
    )
}

fn fresh_output(options: &mut Options) -> Result<(PathBuf, PathBuf)> {
    let repo = fs::canonicalize(env::current_dir()?)?;
    let output = if options.output.is_absolute() {
        options.output.clone()
    } else {
        repo.join(&options.output)
    };
    require(!output.exists(), "Fresh output directory required")?;
    Ok((repo, output))
}

fn pin(options: &mut Options, repo: &std::path::Path, output: &std::path::Path) -> Result<()> {
    let sway = immutable(&options.sway)?;
    let client = immutable(&options.client)?;
    let keyboard = immutable(&options.keyboard)?;
    let xwayland = immutable(&options.xwayland)?;
    let vendor = if options.effects {
        let path = options
            .egl_vendor
            .clone()
            .or_else(|| env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").map(PathBuf::from))
            .ok_or("Effects require pinned EGL vendor")?;
        Some(immutable(&path)?)
    } else {
        None
    };
    let revision = Command::new(program("git")?)
        .args([
            "-C",
            repo.to_str().ok_or("Repository path invalid")?,
            "rev-parse",
            "HEAD",
        ])
        .output()?;
    require(revision.status.success(), "Source revision unavailable")?;
    options.sway = sway;
    options.client = client;
    options.keyboard = keyboard;
    options.xwayland = xwayland;
    options.egl_vendor = vendor;
    options.output = output.to_owned();
    options.parent_net = Some(
        fs::read_link("/proc/self/ns/net")?
            .to_string_lossy()
            .into_owned(),
    );
    options.revision = Some(String::from_utf8(revision.stdout)?.trim().to_owned());
    Ok(())
}

fn launch(options: &mut Options, repo: &std::path::Path, output: &std::path::Path) -> Result<()> {
    fs::create_dir_all(output)?;
    fs::set_permissions(output, fs::Permissions::from_mode(0o700))?;
    let mut command = Command::new(program("timeout")?);
    command
        .arg("120s")
        .arg(program("lumen-application-isolation")?)
        .arg("run")
        .arg("--source")
        .arg(repo)
        .arg("--output")
        .arg(output);
    if options.effects {
        command.arg("--software-graphics");
    }
    let status = command
        .arg("--")
        .arg(env::current_exe()?)
        .args(args_for(options, false))
        .status()?;
    require(
        status.success(),
        format!("Private Xwayland boundary exited {status}"),
    )
}
