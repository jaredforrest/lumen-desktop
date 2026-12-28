use super::*;
pub(super) fn run_command(
    program: &str,
    args: &[&str],
    vars: &BTreeMap<String, String>,
) -> Result<String> {
    let result = Command::new(program)
        .args(args)
        .env_clear()
        .envs(vars)
        .output()
        .map_err(|error| fail(format!("Spawn {program} {args:?}: {error}")))?;
    ensure(
        result.status.success(),
        format!(
            "{program} {args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}
pub(super) fn launcher_env(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let result = Command::new(launcher)
        .arg("--print-env0")
        .output()
        .map_err(|error| {
            fail(format!(
                "Read launcher environment {}: {error}",
                launcher.display()
            ))
        })?;
    ensure(result.status.success(), "Launcher environment unavailable")?;
    let mut vars = BTreeMap::new();
    for part in result.stdout.split(|byte| *byte == 0) {
        if let Some((name, value)) = std::str::from_utf8(part)?.split_once('=') {
            vars.insert(name.into(), value.into());
        }
    }
    Ok(vars)
}
impl Managed {
    pub(super) fn launch(
        program: &str,
        args: &[&str],
        vars: &BTreeMap<String, String>,
        log: &Path,
        stdin: bool,
    ) -> Result<Self> {
        let file = File::create(log)?;
        Ok(Self(
            Command::new(program)
                .args(args)
                .env_clear()
                .envs(vars)
                .stdin(if stdin { Stdio::piped() } else { Stdio::null() })
                .stdout(Stdio::from(file.try_clone()?))
                .stderr(Stdio::from(file))
                .process_group(0)
                .spawn()?,
        ))
    }
    pub(super) fn write(&mut self, command: &str) -> Result<()> {
        self.0
            .stdin
            .as_mut()
            .ok_or("Missing child stdin")?
            .write_all(command.as_bytes())?;
        self.0
            .stdin
            .as_mut()
            .ok_or("Missing child stdin")?
            .flush()?;
        Ok(())
    }
}
impl Drop for Managed {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
            let end = Instant::now() + Duration::from_secs(3);
            while self.0.try_wait().ok().flatten().is_none() {
                if Instant::now() >= end {
                    unsafe {
                        libc::killpg(self.0.id() as i32, libc::SIGKILL);
                    }
                    let _ = self.0.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(30));
            }
        }
    }
}
