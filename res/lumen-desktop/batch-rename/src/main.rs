use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::ffi::{CString, OsStr};
use std::io::{self, BufRead, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Facts {
    device: u64,
    inode: u64,
    mode: u32,
    size: i64,
    mtime_ns: i128,
    ctime_ns: i128,
}
impl Facts {
    fn of(info: libc::stat) -> Self {
        Self {
            device: info.st_dev,
            inode: info.st_ino,
            mode: info.st_mode,
            size: info.st_size,
            mtime_ns: (info.st_mtime as i128) * 1_000_000_000 + info.st_mtime_nsec as i128,
            ctime_ns: (info.st_ctime as i128) * 1_000_000_000 + info.st_ctime_nsec as i128,
        }
    }
    fn stable_after_rename(self, other: Self) -> bool {
        self.device == other.device
            && self.inode == other.inode
            && self.mode == other.mode
            && self.size == other.size
            && self.mtime_ns == other.mtime_ns
    }
}

#[derive(Clone)]
struct Row {
    path: String,
    before: String,
    after: String,
    status: &'static str,
    error: String,
    facts: Option<Facts>,
}
impl Row {
    fn public(&self) -> Value {
        json!({"path":self.path,"before":self.before,"after":self.after,
            "status":self.status,"error":self.error})
    }
}
struct Plan {
    created: Instant,
    parent: PathBuf,
    parent_identity: (u64, u64),
    rows: Vec<Row>,
    executable: bool,
}
#[derive(Default)]
struct Plans {
    values: HashMap<String, Plan>,
}

fn c_name(value: &OsStr) -> Result<CString> {
    CString::new(value.as_bytes()).map_err(|_| "A captured local selection is required".into())
}
fn io_error(error: io::Error) -> String {
    error.to_string()
}
fn directory(path: &Path) -> Result<OwnedFd> {
    let name = c_name(path.as_os_str())?;
    let fd = unsafe {
        libc::open(
            name.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(io_error(io::Error::last_os_error()));
    }
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}
fn fd_stat(fd: &OwnedFd) -> Result<Facts> {
    let mut value = std::mem::MaybeUninit::<libc::stat>::uninit();
    if unsafe { libc::fstat(fd.as_raw_fd(), value.as_mut_ptr()) } != 0 {
        return Err(io_error(io::Error::last_os_error()));
    }
    Ok(Facts::of(unsafe { value.assume_init() }))
}
fn at_stat(fd: &OwnedFd, name: &str) -> Result<Option<Facts>> {
    let name = c_name(OsStr::new(name))?;
    let mut value = std::mem::MaybeUninit::<libc::stat>::uninit();
    if unsafe {
        libc::fstatat(
            fd.as_raw_fd(),
            name.as_ptr(),
            value.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } == 0
    {
        return Ok(Some(Facts::of(unsafe { value.assume_init() })));
    }
    let error = io::Error::last_os_error();
    if error.kind() == io::ErrorKind::NotFound {
        Ok(None)
    } else {
        Err(io_error(error))
    }
}
fn rename_noreplace(fd: &OwnedFd, before: &str, after: &str) -> Result<()> {
    let before = c_name(OsStr::new(before))?;
    let after = c_name(OsStr::new(after))?;
    let value = unsafe {
        libc::renameat2(
            fd.as_raw_fd(),
            before.as_ptr(),
            fd.as_raw_fd(),
            after.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if value == 0 {
        Ok(())
    } else {
        Err(io_error(io::Error::last_os_error()))
    }
}
fn random_token() -> Result<String> {
    let mut bytes = [0_u8; 24];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(io_error)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

mod execute;
mod preview;
mod rules;
impl Plans {
    fn prune(&mut self) {
        self.values
            .retain(|_, plan| plan.created.elapsed() < Duration::from_secs(300));
    }
    fn cancel(&mut self, token: &Value) -> Value {
        if let Some(token) = token.as_str() {
            self.values.remove(token);
        }
        json!({"canceled":true})
    }
    fn dispatch(&mut self, request: &Value) -> Result<Value> {
        match request["action"].as_str() {
            Some("rename-preview") => self.preview(request),
            Some("rename-confirm") => self.execute(request),
            Some("rename-cancel") => Ok(self.cancel(&request["token"])),
            _ => Err("Unsupported rename request".into()),
        }
    }
}
fn main() {
    unsafe {
        libc::umask(0o077);
    }
    let stdin = io::stdin();
    let mut plans = Plans::default();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let result = serde_json::from_str::<Value>(&line)
            .map_err(|_| "Invalid rename request".to_owned())
            .and_then(|request| {
                let id = request.get("id").cloned().unwrap_or(Value::Null);
                let action = request.get("action").cloned().unwrap_or(Value::Null);
                plans
                    .dispatch(&request)
                    .map(|mut value| {
                        value["id"] = id.clone();
                        value["action"] = action.clone();
                        value
                    })
                    .map_err(|error| json!({"id":id,"action":action,"error":error}).to_string())
            });
        let value = match result {
            Ok(value) => value,
            Err(error) => serde_json::from_str(&error).unwrap_or_else(|_| json!({"error":error})),
        };
        println!("{value}");
        let _ = io::stdout().flush();
    }
}

#[cfg(test)]
mod tests;
