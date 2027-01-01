//! Private placement preferences for registered singleton windows.
use super::{Result, Row, rect, truthy};
use serde_json::{Value, json};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 16_384;

pub fn owner_key(value: &str) -> Result<&str> {
    if matches!(value, "settings.main" | "calendar.main") {
        Ok(value)
    } else {
        Err("Unsupported owned geometry registration".into())
    }
}

mod validation;
use validation::{dimension, document, record};
fn desktop_directory() -> PathBuf {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
        })
        .join("lumen-desktop")
}
pub fn state_directory() -> PathBuf {
    desktop_directory().join("owned-geometry")
}

pub struct Store {
    pub directory: PathBuf,
}
impl Store {
    pub fn new(directory: Option<PathBuf>) -> Self {
        Self {
            directory: directory.unwrap_or_else(state_directory),
        }
    }

    fn lock(&self) -> Result<File> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.directory)
            .map_err(|e| e.to_string())?;
        let info = fs::symlink_metadata(&self.directory).map_err(|e| e.to_string())?;
        // SAFETY: getuid takes no arguments and returns the real UID for the placement state check.
        if !info.is_dir() || info.uid() != unsafe { libc::getuid() } {
            return Err("Owned geometry state directory is unsafe".into());
        }
        if info.mode() & 0o077 != 0 {
            return Err("Owned geometry state directory is not private".into());
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(self.directory.join(".placements.lock"))
            .map_err(|e| e.to_string())?;
        let info = lock.metadata().map_err(|e| e.to_string())?;
        if !info.is_file()
            // SAFETY: getuid takes no arguments and returns the real UID for the placement state check.
            || info.uid() != unsafe { libc::getuid() }
            || info.nlink() != 1
            || info.mode() & 0o077 != 0
        {
            return Err("Owned geometry state lock is unsafe".into());
        }
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            if lock.try_lock().is_ok() {
                return Ok(lock);
            }
            if Instant::now() >= deadline {
                return Err("Owned geometry state is busy".into());
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn read(&self) -> Result<Value> {
        let path = self.directory.join("placements.json");
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(json!({"version":1,"owners":{}}));
            }
            Err(error) => return Err(error.to_string()),
        };
        let info = file.metadata().map_err(|e| e.to_string())?;
        if !info.is_file()
            // SAFETY: getuid takes no arguments and returns the real UID for the placement state check.
            || info.uid() != unsafe { libc::getuid() }
            || info.nlink() != 1
            || info.mode() & 0o077 != 0
            || info.len() > MAX_BYTES
        {
            return Err("Owned geometry state file is unsafe".into());
        }
        let mut raw = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut raw)
            .map_err(|e| e.to_string())?;
        if raw.len() as u64 > MAX_BYTES {
            return Err("Owned geometry state exceeds supported size".into());
        }
        document(&serde_json::from_slice::<Value>(&raw).map_err(|e| e.to_string())?)
    }

    pub fn get(&self, owner: &str) -> Result<Option<Value>> {
        owner_key(owner)?;
        let _guard = self.lock()?;
        Ok(self.read()?["owners"].get(owner).cloned())
    }

    pub fn put(&self, owner: &str, placement: &Value) -> Result<bool> {
        owner_key(owner)?;
        let placement = record(placement)?;
        let _guard = self.lock()?;
        let mut current = self.read()?;
        if current["owners"][owner] == placement {
            return Ok(false);
        }
        current["owners"][owner] = placement;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let temporary = self
            .directory
            .join(format!(".owned-geometry-{}-{stamp}", std::process::id()));
        let result = (|| -> Result<()> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temporary)
                .map_err(|e| e.to_string())?;
            serde_json::to_writer(&mut file, &current).map_err(|e| e.to_string())?;
            file.write_all(b"\n")
                .and_then(|_| file.flush())
                .and_then(|_| file.sync_all())
                .map_err(|e| e.to_string())?;
            fs::rename(&temporary, self.directory.join("placements.json"))
                .map_err(|e| e.to_string())?;
            File::open(&self.directory)
                .and_then(|dir| dir.sync_all())
                .map_err(|e| e.to_string())
        })();
        let _ = fs::remove_file(temporary);
        result?;
        Ok(true)
    }
}

mod placement;
pub use placement::{eligible, observed, output_for, restore_plan};
pub fn enabled() -> bool {
    let path = env::var_os("LUMEN_APPEARANCE_STATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| desktop_directory().join("appearance.json"));
    fs::metadata(&path).is_ok_and(|info| info.len() <= 1024 * 1024)
        && fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|value| value["windowsPreferences"]["rememberOwnedGeometry"] == true)
}

#[cfg(test)]
mod storage_tests;
#[cfg(test)]
mod tests;
