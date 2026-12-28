use super::*;
use std::collections::BTreeMap;
use std::os::fd::FromRawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
fn pipe() -> Result<(File, File)> {
    let mut fds = [0; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok((unsafe { File::from_raw_fd(fds[0]) }, unsafe {
        File::from_raw_fd(fds[1])
    }))
}
fn nonblocking(file: &File) -> Result<()> {
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };
    if flags < 0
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
        unsafe {
            cmd.pre_exec(move || {
                for fd in [child_input, child_output] {
                    if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                libc::setsid();
                Ok(())
            });
        }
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
                unsafe {
                    libc::killpg(self.process.id() as i32, libc::SIGTERM);
                }
                let term_end = Instant::now() + Duration::from_secs(3);
                while self.process.try_wait()?.is_none() && Instant::now() < term_end {
                    std::thread::sleep(Duration::from_millis(20));
                }
                if self.process.try_wait()?.is_none() {
                    unsafe {
                        libc::killpg(self.process.id() as i32, libc::SIGKILL);
                    }
                }
            }
        }
        let _ = self.process.wait();
        Ok(())
    }
}
