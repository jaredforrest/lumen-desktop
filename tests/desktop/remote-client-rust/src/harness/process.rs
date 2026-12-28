use super::*;
impl Harness {
    pub fn command(&self, program: impl AsRef<Path>) -> Command {
        let mut command = Command::new(program.as_ref());
        command.env_clear().envs(&self.env);
        command
    }
    pub fn launch(
        &mut self,
        program: impl AsRef<Path>,
        args: &[OsString],
        log: &str,
    ) -> Result<usize> {
        let file = File::create(self.out.join(log))?;
        let mut command = self.command(program);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file));
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn()?;
        self.children.push(child);
        Ok(self.children.len() - 1)
    }
    pub fn launch_s(
        &mut self,
        program: impl AsRef<Path>,
        args: &[&str],
        log: &str,
    ) -> Result<usize> {
        self.launch(
            program,
            &args.iter().map(OsString::from).collect::<Vec<_>>(),
            log,
        )
    }
    pub fn call(&self, program: impl AsRef<Path>, args: &[&str]) -> Result<String> {
        let output = self
            .command("timeout")
            .arg("8s")
            .arg(program.as_ref())
            .args(args)
            .output()?;
        ensure(
            output.status.success(),
            format!(
                "Private tool failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
    pub fn quiet(&self, program: impl AsRef<Path>, args: &[&str]) -> Result<()> {
        let status = self
            .command("timeout")
            .arg("10s")
            .arg(program.as_ref())
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        ensure(status.success(), "Private provisioning command failed")
    }
    pub fn stop(&mut self, index: usize) -> Result<()> {
        let child = &mut self.children[index];
        if child.try_wait()?.is_none() {
            unsafe {
                libc::killpg(child.id() as i32, libc::SIGTERM);
            }
            let until = Instant::now() + Duration::from_secs(3);
            while child.try_wait()?.is_none() && Instant::now() < until {
                pause(20);
            }
            if child.try_wait()?.is_none() {
                unsafe {
                    libc::killpg(child.id() as i32, libc::SIGKILL);
                }
                child.wait()?;
            }
        }
        Ok(())
    }
    pub fn client_stop(&mut self) -> Result<()> {
        if let Some(pid) = self.clients.last() {
            unsafe {
                libc::killpg(*pid as i32, libc::SIGTERM);
            }
            let until = Instant::now() + Duration::from_secs(3);
            while Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < until {
                unsafe {
                    libc::waitpid(*pid as i32, std::ptr::null_mut(), libc::WNOHANG);
                }
                pause(20);
            }
            if Path::new(&format!("/proc/{pid}")).exists() {
                unsafe {
                    libc::killpg(*pid as i32, libc::SIGKILL);
                    libc::waitpid(*pid as i32, std::ptr::null_mut(), 0);
                }
            }
        }
        Ok(())
    }
}
