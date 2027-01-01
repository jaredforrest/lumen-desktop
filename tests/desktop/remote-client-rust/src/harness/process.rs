use super::*;
pub(super) fn isolate(command: &mut Command) {
    // SAFETY: The post-fork hook calls only setsid and captures errno
    // on failure. It does not allocate, acquire locks or capture state.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

fn signal_group(pid: u32, signal: libc::c_int) -> Result<()> {
    let group = libc::pid_t::try_from(pid)?;
    ensure(group > 1, "Invalid private session")?;
    // SAFETY: Callers verify a live, unreaped child created with setsid.
    // The positive group ID can only refer to its private process group.
    if unsafe { libc::killpg(group, signal) } != 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error.into());
        }
    }
    Ok(())
}

fn pending(pid: u32, flags: libc::c_int) -> Result<bool> {
    let child = libc::pid_t::try_from(pid)?;
    ensure(child > 1, "Invalid adapter child")?;
    // SAFETY: A positive ID selects one child only. The status pointer
    // may be null because this teardown only needs to know if it exited.
    let result = unsafe { libc::waitpid(child, std::ptr::null_mut(), flags) };
    if result < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(result == 0)
}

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
        isolate(&mut command);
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
            signal_group(child.id(), libc::SIGTERM)?;
            let until = Instant::now() + Duration::from_secs(3);
            while child.try_wait()?.is_none() && Instant::now() < until {
                pause(20);
            }
            if child.try_wait()?.is_none() {
                signal_group(child.id(), libc::SIGKILL)?;
                child.wait()?;
            }
        }
        Ok(())
    }
    pub fn client_stop(&mut self) -> Result<()> {
        let Some(&pid) = self.clients.last() else {
            return Ok(());
        };
        if pending(pid, libc::WNOHANG)? {
            signal_group(pid, libc::SIGTERM)?;
            let until = Instant::now() + Duration::from_secs(3);
            while pending(pid, libc::WNOHANG)? {
                if Instant::now() >= until {
                    signal_group(pid, libc::SIGKILL)?;
                    pending(pid, 0)?;
                    break;
                }
                pause(20);
            }
        }
        self.clients.pop();
        Ok(())
    }
}
