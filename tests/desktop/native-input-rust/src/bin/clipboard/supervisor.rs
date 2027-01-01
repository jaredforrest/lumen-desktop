use super::*;

fn proc_zombie(pid: i32) -> bool {
    let p = PathBuf::from(format!("/proc/{pid}/stat"));
    fs::read_to_string(p).map_or(true, |s| {
        s.split_once(") ")
            .is_some_and(|(_, tail)| tail.starts_with('Z'))
    })
}
pub(super) fn systemctl_shim() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    ensure(
        args.len() == 3
            && args[0] == "--user"
            && ["start", "stop"].contains(&args[1].as_str())
            && args[2] == "lumen-clipboard-history.service",
        "Unexpected private systemctl request",
    )?;
    let out = PathBuf::from(env::var("CLIPBOARD_NATIVE_OUTPUT")?);
    let pidfile = out.join("watcher.pid");
    let failure = out.join("control-failure");
    if failure.exists() && fs::read_to_string(&failure)? == args[1] {
        return Err(fail("Injected private systemctl failure"));
    }
    if args[1] == "start" {
        watch(&out, &pidfile)?;
    } else if pidfile.exists() {
        stop(&pidfile)?;
    }
    Ok(())
}

fn watch(out: &std::path::Path, pidfile: &std::path::Path) -> Result<()> {
    if pidfile.exists() {
        let old: i32 = fs::read_to_string(pidfile)?.trim().parse()?;
        if !proc_zombie(old) {
            return Ok(());
        }
    }
    let mut command = Command::new(env::var("LUMEN_CLIPBOARD_COMMAND")?);
    command.arg("watch");
    if out.join("empty-provider").exists() {
        command.env(
            "WAYLAND_DISPLAY",
            fs::read_to_string(out.join("empty-provider"))?,
        );
    }
    let log = OpenOptions::new()
        .append(true)
        .create(true)
        .open(out.join("watcher.log"))?;
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .process_group(0)
        .spawn()?;
    fs::write(
        pidfile.with_extension("start"),
        proc_start(child.id().try_into()?)?,
    )?;
    fs::write(pidfile, child.id().to_string())?;
    Ok(())
}

fn stop(pidfile: &std::path::Path) -> Result<()> {
    let pid: i32 = fs::read_to_string(pidfile)?.trim().parse()?;
    if !proc_zombie(pid) {
        let task = Process::pin(pid.try_into()?)?;
        let start = fs::read_to_string(pidfile.with_extension("start"))?;
        ensure(
            start == proc_start(pid)?,
            "Watcher identity changed before shutdown",
        )?;
        task.send_scoped(libc::SIGTERM, libc::PIDFD_SIGNAL_PROCESS_GROUP)?;
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !proc_zombie(pid) {
        ensure(
            std::time::Instant::now() < deadline,
            "Private watcher did not stop",
        )?;
        pause(20)
    }
    fs::remove_file(pidfile)?;
    fs::remove_file(pidfile.with_extension("start"))?;
    Ok(())
}
