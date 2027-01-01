#[path = "../../runtime-support/process.rs"]
mod procfs;
use super::{AsRawFd, FromRawFd, MetadataExt, OwnedFd, PathBuf, Result, Value, fs, json};
pub(super) fn identity(pid: u64) -> Result<Value> {
    if pid < 2 || pid > i32::MAX as u64 {
        return Err("Invalid application process".into());
    }
    let root = PathBuf::from(format!("/proc/{pid}"));
    if fs::metadata(&root)
        .map_err(|error| error.to_string())?
        .uid()
        != unsafe { libc::getuid() }
    {
        return Err("Application process has an unexpected owner".into());
    }
    let (start, uids) = procfs::identity_fields(&root)?;
    if uids.len() != 4
        || uids
            .iter()
            .any(|uid| *uid != unsafe { libc::getuid() })
    {
        return Err("Privileged application processes cannot be terminated here".into());
    }
    let executable = root.join("exe");
    let resolved = fs::canonicalize(&executable).map_err(|error| error.to_string())?;
    let info = fs::metadata(&executable).map_err(|error| error.to_string())?;
    if resolved
        .file_name()
        .is_some_and(|name| name.to_string_lossy().contains("quickshell"))
    {
        return Err("The desktop shell cannot be force quit".into());
    }
    Ok(json!({"pid":pid,"start":start,"device":info.dev(),"inode":info.ino()}))
}
pub(super) fn pidfd(pid: u64) -> Result<OwnedFd> {
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) };
    if fd < 0 {
        return Err("Safe process handles are unavailable on this system".into());
    }
    Ok(unsafe { OwnedFd::from_raw_fd(fd as i32) })
}
pub(super) fn terminate(fd: &OwnedFd) -> Result<bool> {
    let status = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd.as_raw_fd(),
            libc::SIGKILL,
            0 as *const libc::siginfo_t,
            0,
        )
    };
    if status == 0 {
        return Ok(true);
    }
    let error = std::io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::ESRCH) {
        return Ok(false);
    }
    Err(error.to_string())
}
