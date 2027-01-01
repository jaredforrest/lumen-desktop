use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
pub mod cooperative;
pub mod events;
pub mod inventory;
pub mod mru;
pub mod session;
pub mod windows;

pub type Result<T> = std::result::Result<T, String>;
pub const MAX_PROCESSES: usize = 512;
pub const MAX_APP_IDS: usize = 32;
pub const MAX_FRAME: usize = 16 * 1024 * 1024;

mod ipc;
pub use ipc::{epoch, receive, send, window_nodes};
mod process;
use process::{exited, pidfd};
pub use process::{process_identity, source_process_identity, valid_app_id, valid_identity};
mod focus;
mod load;
mod observations;
mod recovery;
mod save;
pub struct Process {
    pub identity: Value,
    pub handle: OwnedFd,
    pub apps: BTreeSet<String>,
}
pub struct Lifecycle {
    pub processes: BTreeMap<u32, Process>,
    pub windows: HashMap<(u32, String), Vec<Value>>,
    pub epoch: Option<String>,
    pub activation_history: mru::History,
    pub window_history: windows::History,
    pub current_source_focus: Value,
    pub native_coverage_complete: bool,
    pub native_guard_available: bool,
    pub shell_owner: Option<Value>,
    pub inventory: inventory::Inventory,
    focus_witnesses: HashMap<i64, Option<(u32, Value, String)>>,
}
impl Default for Lifecycle {
    fn default() -> Self {
        Self {
            processes: BTreeMap::new(),
            windows: HashMap::new(),
            epoch: None,
            activation_history: mru::History::default(),
            window_history: windows::History::default(),
            current_source_focus: Value::Null,
            native_coverage_complete: false,
            native_guard_available: false,
            shell_owner: None,
            inventory: inventory::Inventory::default(),
            focus_witnesses: HashMap::new(),
        }
    }
}
impl Lifecycle {
    pub fn native_observation(&self) -> Option<Value> {
        self.inventory.observation(self).ok()
    }
    pub fn require_inventory(&self, witness: &Value) -> Result<()> {
        self.inventory.require(self, witness)
    }
    pub fn bind_shell_owner(&mut self, pid: u32) {
        self.shell_owner = source_process_identity(pid).ok();
    }
    pub fn close(&mut self) {
        self.processes.clear();
        self.windows.clear();
        self.epoch = None;
        self.activation_history = mru::History::default();
        self.window_history = windows::History::default();
        self.current_source_focus = Value::Null;
        self.native_coverage_complete = false;
        self.native_guard_available = false;
        self.inventory.clear();
        self.focus_witnesses.clear();
    }
}
struct RecoveryLease {
    file: File,
    owner_pid: libc::pid_t,
}
impl AsRawFd for RecoveryLease {
    fn as_raw_fd(&self) -> i32 {
        self.file.as_raw_fd()
    }
}
impl Drop for RecoveryLease {
    fn drop(&mut self) {
        // Closing our descriptor alone can leave this open-file-description
        // lock held by a concurrent fork until its CLOEXEC descriptor closes.
        // The lease belongs to this store's lifetime, not that transient copy.
        // SAFETY: getpid is async-signal-safe even in the forked lease holder.
        if unsafe { libc::getpid() } == self.owner_pid {
            // SAFETY: Only the creating process unlocks its still-owned descriptor.
            unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
        }
    }
}
pub struct ObservationStore {
    pub directory: PathBuf,
    pub epoch: String,
    pub boot_id: String,
    lock: RecoveryLease,
    previous: Option<Vec<u8>>,
    pub warning: String,
}
#[cfg(test)]
mod lease_tests;
pub struct Recovery {
    pub processes: Vec<Value>,
    pub history: mru::History,
    pub windows: windows::History,
}
