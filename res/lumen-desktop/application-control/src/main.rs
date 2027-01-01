mod x11;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

type Result<T> = std::result::Result<T, String>;
const MAX_WINDOWS: usize = 100;
const LIFETIME: f64 = 60.0;
const MAX_FRAME: usize = 1024 * 1024;

fn now() -> f64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: time is an exclusive, aligned timespec for this clock query.
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time) } != 0 {
        return 0.0;
    }
    time.tv_sec as f64 + time.tv_nsec as f64 / 1_000_000_000.0
}

mod process;
mod receipt;
mod selection;
mod window;
use process::{identity, pidfd, terminate};
#[cfg(test)]
use window::window_nodes;
use window::{application_id, tree, verified_window_pid};
fn token() -> Result<String> {
    Ok(fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|error| error.to_string())?
        .trim()
        .replace('-', ""))
}
fn valid_token(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
struct Control {
    directory: PathBuf,
}
impl Control {
    fn new(directory: PathBuf) -> Result<Self> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&directory)
            .map_err(|error| error.to_string())?;
        let info = fs::symlink_metadata(&directory).map_err(|error| error.to_string())?;
        // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
        if !info.is_dir() || info.uid() != unsafe { libc::getuid() } {
            return Err("Invalid confirmation directory".into());
        }
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
            .map_err(|error| error.to_string())?;
        Ok(Self { directory })
    }
    fn locked<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(self.directory.join("lock"))
            .map_err(|error| error.to_string())?;
        let info = lock.metadata().map_err(|error| error.to_string())?;
        // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
        if !info.is_file() || info.uid() != unsafe { libc::getuid() } || info.mode() & 0o077 != 0 {
            return Err("Invalid confirmation lock".into());
        }
        if let Err(error) = lock.lock() {
            return Err(error.to_string());
        }
        work()
    }
    fn receipt(&self, value: &str) -> Result<PathBuf> {
        if !valid_token(value) {
            return Err("Invalid confirmation identity".into());
        }
        Ok(self.directory.join(value))
    }
    fn cancel(&self, value: &str) -> Result<Value> {
        self.locked(|| {
            match fs::remove_file(self.receipt(value)?) {
                Ok(()) => (),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                Err(error) => return Err(error.to_string()),
            }
            Ok(json!({"cancelled":true}))
        })
    }
}
fn request(action: &str, value: &str) -> Result<Value> {
    let root = PathBuf::from(
        std::env::var_os("XDG_RUNTIME_DIR").ok_or("No private desktop runtime directory")?,
    );
    let control = Control::new(root.join("lumen-desktop/force-quit"))?;
    match action {
        "prepare" => {
            control.prepare(&serde_json::from_str(value).map_err(|_| "Invalid selected window")?)
        }
        "confirm" => control.confirm(value),
        "cancel" => control.cancel(value),
        _ => Err("Choose prepare, confirm or cancel".into()),
    }
}
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if let [mode, window] = args.as_slice() {
        if mode == "--x11-peer" {
            match window
                .parse::<u32>()
                .map_err(|error| error.to_string())
                .and_then(x11::peer)
            {
                Ok(pid) => println!("{pid}"),
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(1);
                }
            }
            return;
        }
    }
    let (request_id, action, value) = match args.as_slice() {
        [flag, id, action, value] if flag == "--request-id" => {
            (id.as_str(), action.as_str(), value.as_str())
        }
        [action, value] => ("", action.as_str(), value.as_str()),
        _ => ("", "", ""),
    };
    let result = request(action, value);
    match result {
        Ok(mut value) => {
            value["requestId"] = json!(request_id);
            println!("{value}");
        }
        Err(error) => {
            println!("{}", json!({"error":error,"requestId":request_id}));
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests;
