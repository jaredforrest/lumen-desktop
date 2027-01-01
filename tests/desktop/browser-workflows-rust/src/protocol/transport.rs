use super::*;
use std::collections::BTreeMap;
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
fn pipe() -> Result<(File, File)> {
    let (read, write) = std::io::pipe()?;
    Ok((File::from(OwnedFd::from(read)), File::from(OwnedFd::from(write))))
}
fn nonblocking(file: &File) -> Result<()> {
    // SAFETY: F_GETFL borrows the live pipe descriptor with no variadic argument.
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };
    if flags < 0
        // SAFETY: F_SETFL takes the existing integer flags plus O_NONBLOCK.
        || unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
pub struct PipeTransport {
    pub frames: Frames,
    pub process: Child,
}
impl PipeTransport {
    pub fn start(
        command: &[String],
        environment: &BTreeMap<String, String>,
        log: &Path,
    ) -> Result<Self> {
        if command.is_empty() {
            return Err(fail("Missing browser command"));
        }
        let (incoming, write) = pipe()?;
        let (read, outgoing) = pipe()?;
        let child_input = incoming.as_raw_fd();
        let child_output = outgoing.as_raw_fd();
        let logfile = File::create(log)?;
        let mut cmd = Command::new("lumen-browser-pipe-child");
        cmd.arg(child_input.to_string())
            .arg(child_output.to_string())
            .args(command)
            .env_clear()
            .envs(environment)
            .stdout(Stdio::from(logfile.try_clone()?))
            .stderr(Stdio::from(logfile));
        // SAFETY: The two pipe owners remain live through spawn. The child
        // only clears CLOEXEC via fcntl and reads errno without allocating.
        unsafe {
            cmd.pre_exec(move || {
                for fd in [child_input, child_output] {
                    if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        crate::session::isolate(&mut cmd);
        let process = cmd.spawn()?;
        drop(incoming);
        drop(outgoing);
        nonblocking(&read)?;
        nonblocking(&write)?;
        Ok(Self {
            frames: Frames::new(read, write),
            process,
        })
    }
    pub fn request(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
        timeout: Duration,
    ) -> Result<Value> {
        self.frames.request(method, params, session, timeout)
    }
    pub fn exited(&mut self) -> Result<bool> {
        Ok(self.process.try_wait()?.is_some())
    }
    pub fn close(mut self) -> Result<()> {
        drop(self.frames);
        if self.process.try_wait()?.is_none() {
            let end = Instant::now() + Duration::from_secs(3);
            while self.process.try_wait()?.is_none() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
            }
            if self.process.try_wait()?.is_none() {
                crate::session::signal(&mut self.process, libc::SIGTERM)?;
                let term_end = Instant::now() + Duration::from_secs(3);
                while self.process.try_wait()?.is_none() && Instant::now() < term_end {
                    std::thread::sleep(Duration::from_millis(20));
                }
                if self.process.try_wait()?.is_none() {
                    crate::session::signal(&mut self.process, libc::SIGKILL)?;
                }
            }
        }
        let _ = self.process.wait();
        Ok(())
    }
}
