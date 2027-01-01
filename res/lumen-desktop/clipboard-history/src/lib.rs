//! Opt-in, ephemeral clipboard history with private persistent consent.
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Result<T> = std::result::Result<T, String>;
pub const MAX_BYTES: usize = 256 * 1024;
pub const WARNING: &str = "Copied text may contain secrets. Marked sensitive offers are excluded, but unmarked secrets \
    cannot always be detected. History is local, expires automatically and is cleared at logout.";

pub fn boottime() -> f64 {
    let mut stamp = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: stamp provides aligned writable timespec storage for this synchronous call.
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut stamp) } != 0 {
        return 0.0;
    }
    let mut value = stamp.tv_sec as f64 + stamp.tv_nsec as f64 / 1_000_000_000.0;
    if let Some(path) = std::env::var_os("LUMEN_CLIPBOARD_TEST_CLOCK_OFFSET") {
        if let Ok(offset) = fs::read_to_string(path) {
            value += offset.trim().parse::<f64>().unwrap_or(0.0);
        }
    }
    value
}

pub fn walltime() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0)
}

mod collection;
mod consent;
mod entries;
mod registration;
mod storage;
use storage::{atomic, private_directory, random_id, read_json};
#[cfg(test)]
mod tests;
pub fn process_identity(pid: u32) -> Option<Value> {
    if pid == 0 {
        return None;
    }
    let root = PathBuf::from(format!("/proc/{pid}"));
    // SAFETY: getuid takes no arguments and returns the real UID for the clipboard owner check.
    if fs::metadata(&root).ok()?.uid() != unsafe { libc::getuid() } {
        return None;
    }
    let info = fs::read_to_string(root.join("stat")).ok()?;
    let fields = info
        .rsplit_once(") ")?
        .1
        .split_whitespace()
        .collect::<Vec<_>>();
    if fields.first() == Some(&"Z") {
        return None;
    }
    Some(json!({"pid":pid,"start":fields.get(19)?.parse::<u64>().ok()?}))
}

pub struct History {
    pub runtime: PathBuf,
    pub state: PathBuf,
    pub data: PathBuf,
    pub consent: PathBuf,
    pub limit: usize,
    pub retention: u64,
    now: Arc<dyn Fn() -> f64 + Send + Sync>,
    wall: Arc<dyn Fn() -> f64 + Send + Sync>,
}

pub struct RetentionPolicy {
    pub max_items: usize,
    pub seconds: u64,
}

impl History {
    pub fn new(
        runtime: PathBuf,
        state: PathBuf,
        policy: RetentionPolicy,
        now: Arc<dyn Fn() -> f64 + Send + Sync>,
        wall: Arc<dyn Fn() -> f64 + Send + Sync>,
    ) -> Result<Self> {
        let RetentionPolicy { max_items: limit, seconds: retention } = policy;
        if !(1..=1000).contains(&limit) || !(60..=86400).contains(&retention) {
            return Err("Invalid history policy".into());
        }
        private_directory(&runtime)?;
        private_directory(&state)?;
        Ok(Self {
            data: runtime.join("entries.json"),
            consent: state.join("consent"),
            runtime,
            state,
            limit,
            retention,
            now,
            wall,
        })
    }

    pub fn from_env() -> Result<Self> {
        let runtime = PathBuf::from(
            std::env::var_os("XDG_RUNTIME_DIR")
                .ok_or("A private user runtime directory is required")?,
        );
        let info = fs::symlink_metadata(&runtime).map_err(|error| error.to_string())?;
        // SAFETY: getuid takes no arguments and returns the real UID for the clipboard owner check.
        if !info.is_dir() || info.uid() != unsafe { libc::getuid() } || info.mode() & 0o077 != 0 {
            return Err("User runtime root must be private and owned".into());
        }
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
            });
        let limit = std::env::var("LUMEN_CLIPBOARD_MAX_ITEMS")
            .unwrap_or_else(|_| "100".into())
            .parse()
            .map_err(|_| "Invalid history policy")?;
        let retention = std::env::var("LUMEN_CLIPBOARD_RETENTION_SECONDS")
            .unwrap_or_else(|_| "3600".into())
            .parse()
            .map_err(|_| "Invalid history policy")?;
        Self::new(
            runtime.join("lumen-desktop/clipboard"),
            state.join("lumen-desktop/clipboard"),
            RetentionPolicy { max_items: limit, seconds: retention },
            Arc::new(boottime),
            Arc::new(walltime),
        )
    }

    fn locked<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(self.runtime.join("lock"))
            .map_err(|error| error.to_string())?;
        // SAFETY: getuid takes no arguments and returns the real UID for the clipboard owner check.
        if lock.metadata().map_err(|error| error.to_string())?.uid() != unsafe { libc::getuid() } {
            return Err("Invalid lock owner".into());
        }
        if let Err(error) = lock.lock() {
            return Err(error.to_string());
        }
        work()
    }
}
