use super::{AsRawFd, FromRawFd, MetadataExt, OwnedFd, PathBuf, Result, Value, fs, json};
pub fn process_identity(pid: u32) -> Result<Value> {
    identify_process(pid, false)
}
pub fn source_process_identity(pid: u32) -> Result<Value> {
    identify_process(pid, true)
}
fn identify_process(pid: u32, source_only: bool) -> Result<Value> {
    if pid < 2 {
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
    let raw = fs::read_to_string(root.join("stat")).map_err(|error| error.to_string())?;
    let fields = raw
        .rsplit_once(')')
        .ok_or("Invalid process identity")?
        .1
        .split_whitespace()
        .collect::<Vec<_>>();
    if fields.len() < 20 || fields[0] == "Z" {
        return Err("Application process has already exited".into());
    }
    let start = fields[19]
        .parse::<u64>()
        .map_err(|_| "Invalid process identity")?;
    let status = fs::read_to_string(root.join("status")).map_err(|error| error.to_string())?;
    let uids = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .unwrap_or_default();
    if uids.len() != 4
        || uids
            .iter()
            .any(|uid| uid.parse::<u32>().ok() != Some(unsafe { libc::getuid() }))
    {
        return Err("Privileged application processes cannot be observed here".into());
    }
    let executable = root.join("exe");
    let resolved = fs::canonicalize(&executable).map_err(|error| error.to_string())?;
    if !source_only
        && resolved
            .file_name()
            .is_some_and(|name| name.to_string_lossy().contains("quickshell"))
    {
        return Err("The desktop shell is not an external application".into());
    }
    let info = fs::metadata(&executable).map_err(|error| error.to_string())?;
    Ok(json!({"pid":pid,"start":start,"device":info.dev(),"inode":info.ino()}))
}
pub(super) fn pidfd(pid: u32) -> Result<OwnedFd> {
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(unsafe { OwnedFd::from_raw_fd(fd as i32) })
}
pub(super) fn exited(fd: &OwnedFd) -> bool {
    let mut entry = libc::pollfd {
        fd: fd.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    (unsafe { libc::poll(&mut entry, 1, 0) }) != 0
}
pub fn valid_app_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value != "org.quickshell"
        && !value.chars().any(|ch| ch < ' ' || ch == '\u{7f}')
}
pub fn valid_identity(value: &Value) -> bool {
    value.as_object().is_some_and(|row| {
        row.len() == 4
            && ["pid", "start", "device", "inode"]
                .iter()
                .all(|key| row.get(*key).and_then(Value::as_u64).is_some())
            && row["pid"]
                .as_u64()
                .is_some_and(|pid| pid >= 2 && pid <= u32::MAX as u64)
    })
}
