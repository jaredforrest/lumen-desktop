use super::*;
pub(super) fn launch(
    command: &str,
    args: &[&str],
    envs: &BTreeMap<String, String>,
    log: &Path,
    piped: bool,
) -> Result<Child> {
    let file = File::create(log)?;
    let stderr = file.try_clone()?;
    let mut cmd = Command::new(command);
    cmd.args(args)
        .env_clear()
        .envs(envs)
        .stdout(file)
        .stderr(stderr)
        .stdin(if piped { Stdio::piped() } else { Stdio::null() });
    // SAFETY: The post-fork closure only creates a session and captures errno without locks or allocation.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    Ok(cmd.spawn()?)
}
pub(super) fn call(
    command: &str,
    args: &[&str],
    envs: &BTreeMap<String, String>,
) -> Result<String> {
    let result = Command::new(command)
        .args(args)
        .env_clear()
        .envs(envs)
        .output()?;
    require(
        result.status.success(),
        format!(
            "{command} {args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}
pub(super) fn call_input(
    command: &str,
    args: &[&str],
    envs: &BTreeMap<String, String>,
    input: &[u8],
) -> Result<String> {
    let mut process = Command::new(command)
        .args(args)
        .env_clear()
        .envs(envs)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    process
        .stdin
        .take()
        .ok_or("Missing child stdin")?
        .write_all(input)?;
    let result = process.wait_with_output()?;
    require(
        result.status.success(),
        format!("{command}: {}", String::from_utf8_lossy(&result.stderr)),
    )?;
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}
pub(super) fn private_dir() -> Result<PathBuf> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let private = PathBuf::from(format!(
        "/tmp/nn-{}-{}",
        std::process::id(),
        stamp % 1_000_000_000
    ));
    fs::create_dir(&private)?;
    fs::set_permissions(&private, fs::Permissions::from_mode(0o700))?;
    Ok(private)
}
pub(super) fn launcher_env(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let result = Command::new(launcher).arg("--print-env0").output()?;
    require(result.status.success(), "Launcher environment unavailable")?;
    let mut vars = BTreeMap::new();
    for part in result.stdout.split(|byte| *byte == 0) {
        if let Some((key, value)) = std::str::from_utf8(part)?.split_once('=') {
            vars.insert(key.into(), value.into());
        }
    }
    Ok(vars)
}
