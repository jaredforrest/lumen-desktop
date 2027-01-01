use super::*;
pub(super) fn probe_inside(sentinel: &Path, pty: bool) -> Result<()> {
    check_identity(sentinel)?;
    check_mounts(pty)?;
    check_privileges()?;
    check_loopback()?;
    if !Command::new(env::current_exe()?)
        .arg("nested-user-probe")
        .status()?
        .success()
    {
        return Err(malformed("Nested user namespace unavailable"));
    }
    fs::write(
        "/artifacts/result.json",
        json!({"passed":true,"uid":unsafe{libc::getuid()},"pid":process::id(),
                "network":fs::read_to_string("/proc/net/dev")?,"privatePty":pty})
        .to_string(),
    )?;
    Ok(())
}

fn check_identity(sentinel: &Path) -> Result<()> {
    if process::id() != 1
        || unsafe { libc::geteuid() } == 0
        || env::var_os("FIXTURE_SECRET").is_some()
        || env::var_os("LD_PRELOAD").is_some()
    {
        return Err(malformed("Host identity or secret escaped the boundary"));
    }
    if fs::read_to_string("/proc/sys/kernel/hostname")?.trim() != "fixture"
        || sentinel.exists()
        || Path::new("/persist").exists()
    {
        return Err(malformed("Private hostname or filesystem is incorrect"));
    }
    Ok(())
}
fn check_mounts(pty: bool) -> Result<()> {
    let homes = fs::read_dir("/home")?
        .map(|entry| entry.map(|item| item.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    if homes != [OsString::from("fixture")]
        || ["dri", "snd", "video0"]
            .iter()
            .any(|name| Path::new("/dev").join(name).exists())
    {
        return Err(malformed("Host home or hardware entered the fixture"));
    }
    if Path::new("/dev/pts/ptmx").exists() != pty {
        return Err(malformed("Private PTY policy differs"));
    }
    if OpenOptions::new()
        .append(true)
        .open("/source/README.md")
        .is_ok()
    {
        return Err(malformed("Source became writable"));
    }
    Ok(())
}
fn check_privileges() -> Result<()> {
    let status = fs::read_to_string("/proc/self/status")?;
    if !status.contains("CapEff:\t0000000000000000")
        || !status.contains("CapBnd:\t0000000000000000")
        || !status.contains("NoNewPrivs:\t1")
    {
        return Err(malformed("Namespace capabilities remain"));
    }
    if Path::new("/.old-root").exists()
        || fs::read_to_string("/proc/net/route")?
            .lines()
            .skip(1)
            .any(|line| line.split_whitespace().nth(1) == Some("00000000"))
    {
        return Err(malformed("Old root or default network route remains"));
    }
    Ok(())
}
fn check_loopback() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let worker = thread::spawn(move || -> std::io::Result<()> {
        let (mut stream, _) = listener.accept()?;
        stream.write_all(b"private loopback")
    });
    let mut reply = Vec::new();
    TcpStream::connect(address)?.read_to_end(&mut reply)?;
    worker
        .join()
        .map_err(|_| malformed("Loopback worker panicked"))??;
    if reply != b"private loopback" {
        return Err(malformed("Private loopback failed"));
    }
    Ok(())
}
pub(super) fn probe(source: &Path, output: &Path) -> Result<()> {
    fs::create_dir(output)?;
    fs::set_permissions(output, fs::Permissions::from_mode(0o700))?;
    let private = tempfile::tempdir()?;
    let sentinel = private.path().join("must-not-be-visible");
    fs::write(&sentinel, "synthetic outside boundary")?;
    let mut reports = Vec::new();
    for pty in [false, true] {
        reports.push(probe_mode(source, output, &sentinel, pty)?);
    }
    if fs::read_to_string(sentinel)? != "synthetic outside boundary" {
        return Err(malformed("Host sentinel changed"));
    }
    fs::write(
        output.join("result.json"),
        serde_json::to_string_pretty(&json!({"passed":true,"probes":reports}))?,
    )?;
    Ok(())
}

fn probe_mode(
    source: &Path,
    output: &Path,
    sentinel: &Path,
    pty: bool,
) -> Result<serde_json::Value> {
    let target = output.join(if pty { "private-pty" } else { "default" });
    fs::create_dir(&target)?;
    fs::set_permissions(&target, fs::Permissions::from_mode(0o700))?;
    let args = [
        env::current_exe()?.into_os_string(),
        "probe-inside".into(),
        sentinel.as_os_str().to_owned(),
        if pty { "true" } else { "false" }.into(),
    ];
    let supplied = env::vars_os().chain(std::iter::once((
        "FIXTURE_SECRET".into(),
        "synthetic omitted value".into(),
    )));
    let exit = run_with_environment(
        source,
        &target,
        &args,
        Policy {
            pty,
            ..Policy::default()
        },
        supplied,
    )?;
    if exit != 0 {
        return Err(format!("Isolation probe exited {exit}").into());
    }
    Ok(serde_json::from_str::<serde_json::Value>(
        &fs::read_to_string(target.join("result.json"))?,
    )?)
}
