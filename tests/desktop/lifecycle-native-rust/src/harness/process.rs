use super::*;

pub(super) fn resolve(program: &Path, search: &str) -> Result<PathBuf> {
    if program.components().count() > 1 {
        return Ok(program.to_path_buf());
    }
    for directory in env::split_paths(&OsString::from(search)) {
        let candidate = directory.join(program);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(fail(format!("Command unavailable: {}", program.display())))
}
pub struct Managed(pub Child);
impl Managed {
    fn launch(
        program: &Path,
        args: &[&str],
        vars: &BTreeMap<String, String>,
        log: &Path,
        input: bool,
    ) -> Result<Self> {
        let file = File::create(log)?;
        Ok(Self(
            Command::new(program)
                .args(args)
                .env_clear()
                .envs(vars)
                .stdin(if input { Stdio::piped() } else { Stdio::null() })
                .stdout(Stdio::from(file.try_clone()?))
                .stderr(Stdio::from(file))
                .process_group(0)
                .spawn()?,
        ))
    }
    pub fn stop(&mut self) -> Result<()> {
        if self.0.try_wait()?.is_none() {
            // SAFETY: This fixture created its own group and try_wait confirmed its leader is unreaped.
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
        }
        let end = Instant::now() + Duration::from_secs(5);
        while self.0.try_wait()?.is_none() {
            if Instant::now() >= end {
                // SAFETY: The same group leader is still unreaped at timeout and remains owned through wait.
                unsafe {
                    libc::killpg(self.0.id() as i32, libc::SIGKILL);
                }
                self.0.wait()?;
                break;
            }
            pause(25);
        }
        Ok(())
    }
    pub fn alive(&mut self) -> Result<bool> {
        Ok(self.0.try_wait()?.is_none())
    }
}
impl Drop for Managed {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
impl Fixture {
    pub fn sibling(&self, name: &str) -> Result<PathBuf> {
        Ok(env::current_exe()?
            .parent()
            .ok_or("Executable parent missing")?
            .join(name))
    }
    pub fn launch(&mut self, program: &Path, args: &[&str], log: &str) -> Result<usize> {
        let program = resolve(program, self.vars.get("PATH").ok_or("PATH missing")?)?;
        self.processes.push(Managed::launch(
            &program,
            args,
            &self.vars,
            &self.options.output.join(log),
            false,
        )?);
        Ok(self.processes.len() - 1)
    }
    pub fn launch_input(&mut self, program: &Path, log: &str) -> Result<usize> {
        self.launch_input_args(program, &[], log)
    }
    pub fn launch_input_args(&mut self, program: &Path, args: &[&str], log: &str) -> Result<usize> {
        self.processes.push(Managed::launch(
            program,
            args,
            &self.vars,
            &self.options.output.join(log),
            true,
        )?);
        Ok(self.processes.len() - 1)
    }
    pub fn stop(&mut self, index: usize) -> Result<()> {
        self.processes[index].stop()
    }
    pub fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        let program = resolve(
            Path::new(program),
            self.vars.get("PATH").ok_or("PATH missing")?,
        )?;
        let output = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.vars)
            .output()?;
        require(
            output.status.success(),
            format!(
                "Command failed {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
}
