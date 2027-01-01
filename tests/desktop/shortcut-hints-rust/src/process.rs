use super::*;
pub(super) fn launcher_environment(
    launcher: &Path,
    envs: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher)
        .arg("--print-env0")
        .env_clear()
        .envs(envs)
        .output()?;
    require(output.status.success(), "Shell launcher environment failed")?;
    copy_assets::parse_environment(&output.stdout)
}
impl Children {
    pub(super) fn launch(
        &mut self,
        program: &str,
        args: &[&str],
        envs: &BTreeMap<String, String>,
        log: &Path,
    ) -> Result<usize> {
        let stream = File::create(log)?;
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(envs)
            .stdout(Stdio::from(stream.try_clone()?))
            .stderr(Stdio::from(stream))
            .process_group(0)
            .spawn()?;
        self.0.push(child);
        Ok(self.0.len() - 1)
    }
}
impl Drop for Children {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            if child.try_wait().ok().flatten().is_none() {
                unsafe { libc::killpg(child.id() as i32, libc::SIGTERM) };
            }
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if child.try_wait().ok().flatten().is_some() {
                    break;
                }
                if Instant::now() >= deadline {
                    unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) };
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
        }
    }
}
pub(super) fn wait<T>(
    description: &str,
    mut probe: impl FnMut() -> Result<Option<T>>,
) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Timed out: {description}: {last}")));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
pub(super) fn second_session_runtime(previous: &Path) -> Result<PathBuf> {
    require(previous.is_absolute(), "Private runtime must be absolute")?;
    // Artifact directories can be relative or exceed sockaddr_un's limit.
    // Reuse the already working short private runtime's lifetime instead.
    let path = previous.join("s2");
    fs::create_dir(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    Ok(path)
}
