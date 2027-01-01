//! Private sessions for the browser's disposable desktop services.
use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

pub fn real_uid() -> libc::uid_t {
    // SAFETY: getuid returns the real UID by value without arguments.
    unsafe { libc::getuid() }
}

pub fn isolate(command: &mut Command) {
    // SAFETY: The post-fork hook only calls setsid and reads errno on
    // failure. It captures no state and allocates nothing.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

pub(crate) fn signal(child: &mut Child, signal: libc::c_int) -> io::Result<()> {
    if child.try_wait()?.is_some() {
        return Ok(());
    }
    let group = libc::pid_t::try_from(child.id()).map_err(io::Error::other)?;
    if group <= 1 {
        return Err(io::Error::other("Invalid fixture session"));
    }
    // SAFETY: The unreaped child is a session leader created by isolate.
    // Its PID denotes its private process group, never a special target.
    if unsafe { libc::killpg(group, signal) } < 0 {
        let failure = io::Error::last_os_error();
        if child.try_wait()?.is_none() {
            return Err(failure);
        }
    }
    Ok(())
}

pub fn stop(child: &mut Child) -> io::Result<()> {
    signal(child, libc::SIGTERM)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while child.try_wait()?.is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    signal(child, libc::SIGKILL)?;
    child.wait()?;
    Ok(())
}
