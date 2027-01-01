use super::*;

impl Children {
    pub(super) fn launch(
        &mut self,
        program: &Path,
        args: &[&str],
        envs: &BTreeMap<String, String>,
        log: &Path,
        interactive: bool,
    ) -> Result<usize> {
        let stream = File::create(log)?;
        let mut command = Command::new(program);
        command
            .args(args)
            .env_clear()
            .envs(envs)
            .stdout(Stdio::from(stream.try_clone()?))
            .stderr(Stdio::from(stream))
            .stdin(if interactive {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .process_group(0);
        // SAFETY: The post-fork hook captures nothing, builds the limit on its stack and
        // returns the raw OS error without logging, allocating or borrowing parent state.
        unsafe {
            command.pre_exec(|| {
                let limit = libc::rlimit {
                    rlim_cur: 0,
                    rlim_max: 0,
                };
                if libc::setrlimit(libc::RLIMIT_CORE, &limit) != 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        self.0.push(command.spawn()?);
        Ok(self.0.len() - 1)
    }
    pub(super) fn wait(&mut self, index: usize, seconds: u64) -> Result<std::process::ExitStatus> {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        loop {
            if let Some(status) = self.0[index].try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err(fail("Child did not exit"));
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}
#[path = "../../fixture-support/group_cleanup.rs"]
mod group_cleanup;

impl Drop for Children {
    fn drop(&mut self) {
        group_cleanup::stop(&mut self.0, Duration::from_secs(3));
    }
}
