//! Keep a fixture and its descendants in their own session and process group.
use std::os::unix::process::CommandExt;
use std::process::Command;

pub fn configure(command: &mut Command) {
    // SAFETY: The post-fork callback captures nothing and only calls the
    // async-signal-safe setsid, returning the raw OS error without allocation.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}
