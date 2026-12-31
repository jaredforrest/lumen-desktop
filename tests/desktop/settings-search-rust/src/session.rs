use super::*;
pub(super) fn private_bus(
    vars: &mut BTreeMap<String, String>,
    out: &Path,
    runtime: &Path,
) -> Result<Managed> {
    vars.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}", runtime.join("no-system-bus").display()),
    );
    let config = out.join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            runtime.display()
        ),
    )?;
    let file = File::create(out.join("bus.log"))?;
    let mut process = Command::new(env!("LUMEN_SETTINGS_SEARCH_DBUS_DAEMON"))
        .arg("--nofork")
        .arg("--print-address=1")
        .arg(format!("--config-file={}", config.display()))
        .env_clear()
        .envs(&*vars)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(file))
        .process_group(0)
        .spawn()?;
    let line = BufReader::new(process.stdout.take().ok_or("Bus stdout missing")?)
        .lines()
        .next()
        .ok_or("Bus address missing")??;
    ensure(
        line.starts_with("unix:"),
        "Private bus did not publish an address",
    )?;
    vars.insert("DBUS_SESSION_BUS_ADDRESS".into(), line);
    Ok(Managed(process))
}
pub(super) fn outer(opt: &Options) -> Result<()> {
    let (repo, revision, parent_net) = source(opt)?;
    let boundary = env::var("PATH")?
        .split(':')
        .map(PathBuf::from)
        .map(|dir| dir.join("lumen-application-isolation"))
        .find(|candidate| candidate.is_file())
        .ok_or("Pinned application isolation launcher missing")?;
    let mut command = Command::new(boundary);
    command.args([
        "run",
        "--source",
        &path_string(&repo),
        "--output",
        &path_string(&opt.output),
    ]);
    if opt.effects {
        command.arg("--software-graphics");
    }
    command.arg("--").arg(env::current_exe()?).args([
        "--inside",
        "--launcher",
        &path_string(&opt.launcher),
        "--sway",
        &path_string(&opt.sway),
        "--pointer-tool",
        &path_string(&opt.pointer),
        "--output",
        "/artifacts",
        "--source-revision",
        &revision,
        "--parent-net",
        &parent_net,
    ]);
    if opt.effects {
        let path = opt
            .egl
            .clone()
            .or_else(|| env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").map(PathBuf::from))
            .ok_or("Mesa vendor missing")?;
        let path = immutable_path(&path, "Mesa vendor")?;
        command.args(["--effects", "--egl-vendor", &path_string(&path)]);
    }
    let status = command.status()?;
    ensure(
        status.success(),
        format!("Settings search fixture exited {status}"),
    )
}
fn source(opt: &Options) -> Result<(PathBuf, String, String)> {
    fs::create_dir(&opt.output)?;
    for path in [&opt.launcher, &opt.sway, &opt.pointer] {
        ensure(
            path.canonicalize()?.starts_with("/nix/store/"),
            format!("Unpinned tool: {}", path.display()),
        )?;
    }
    let repo = env::current_dir()?;
    let git = Command::new("git")
        .args(["-C", &path_string(&repo), "rev-parse", "HEAD"])
        .output()?;
    ensure(git.status.success(), "Source revision unavailable")?;
    let revision = String::from_utf8(git.stdout)?.trim().to_owned();
    let parent_net = path_string(&fs::read_link("/proc/self/ns/net")?);
    Ok((repo, revision, parent_net))
}
