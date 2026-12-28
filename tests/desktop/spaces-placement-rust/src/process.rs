use super::*;
pub(super) fn output(
    command: &str,
    args: &[&str],
    envs: &BTreeMap<String, String>,
) -> Result<String> {
    let result = Command::new(command)
        .args(args)
        .env_clear()
        .envs(envs)
        .output()?;
    check(
        result.status.success(),
        format!(
            "{command} {args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}
pub(super) fn json_call(
    command: &str,
    args: &[&str],
    envs: &BTreeMap<String, String>,
) -> Result<Value> {
    let response = output(command, args, envs)?;
    if response.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&response)
        .map_err(|error| fail(format!("{command} {args:?}: {error}: {response}")))
}
pub(super) fn wait<T>(name: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Timed out waiting for {name}: {last}")));
        }
        pause(50);
    }
}
pub(super) fn launch(
    command: &str,
    args: &[&str],
    envs: &BTreeMap<String, String>,
    log: &Path,
) -> Result<Child> {
    let file = File::create(log)?;
    let stderr = file.try_clone()?;
    let mut child = Command::new(command);
    child
        .args(args)
        .env_clear()
        .envs(envs)
        .stdout(file)
        .stderr(stderr);
    unsafe {
        child.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    Ok(child.spawn()?)
}
impl Children {
    pub(super) fn launch(
        &mut self,
        command: &str,
        args: &[&str],
        envs: &BTreeMap<String, String>,
        log: &Path,
    ) -> Result<usize> {
        self.0.push(launch(command, args, envs, log)?);
        Ok(self.0.len() - 1)
    }
}
impl Drop for Children {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            if child.try_wait().ok().flatten().is_none() {
                unsafe {
                    libc::killpg(child.id() as i32, libc::SIGTERM);
                }
            }
        }
        for child in self.0.iter_mut().rev() {
            let deadline = Instant::now() + Duration::from_secs(5);
            while child.try_wait().ok().flatten().is_none() {
                if Instant::now() >= deadline {
                    unsafe {
                        libc::killpg(child.id() as i32, libc::SIGKILL);
                    }
                    let _ = child.wait();
                    break;
                }
                pause(25);
            }
        }
    }
}
pub(super) fn first(root: &Path, prefix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .find(|p| {
            p.file_name().is_some_and(|name| {
                name.to_string_lossy().starts_with(prefix)
                    && !name.to_string_lossy().ends_with(".lock")
            })
        }))
}
pub(super) fn launcher_env(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let result = Command::new(launcher).arg("--print-env0").output()?;
    check(result.status.success(), "Launcher environment unavailable")?;
    let mut vars = BTreeMap::new();
    for bytes in result.stdout.split(|b| *b == 0) {
        if let Some((key, value)) = String::from_utf8_lossy(bytes).split_once('=') {
            vars.insert(key.to_owned(), value.to_owned());
        }
    }
    Ok(vars)
}
