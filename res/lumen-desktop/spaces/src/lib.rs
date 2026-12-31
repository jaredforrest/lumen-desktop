use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;
use uuid::Uuid;
pub mod display_runtime;
pub mod groups;
pub mod projection;

pub type Result<T> = std::result::Result<T, String>;
fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key].as_str().ok_or_else(|| format!("Missing {key}"))
}
fn number(value: &Value, key: &str) -> Result<i64> {
    value[key].as_i64().ok_or_else(|| format!("Missing {key}"))
}
fn default_state() -> Value {
    json!({"version":1,"desktops":{},"assignments":{},"counter":0,"auto_reorder":true,"revision":0,"created_counter":0})
}
fn new_id() -> String {
    Uuid::new_v4().to_string()
}

pub struct Policy {
    pub path: PathBuf,
    pub state: Value,
    pub current: HashMap<i64, String>,
    pub outputs: BTreeMap<String, String>,
    pub workspaces: Vec<Value>,
    pub display_status: Option<Value>,
    pub display_packet: Option<Value>,
    pub display_generation: Option<Value>,
    lock: Option<File>,
}
impl Policy {
    pub fn open(path: PathBuf) -> Result<Self> {
        let mut policy = Self {
            path,
            state: default_state(),
            current: HashMap::new(),
            outputs: BTreeMap::new(),
            workspaces: Vec::new(),
            display_status: None,
            display_packet: None,
            display_generation: None,
            lock: None,
        };
        policy.lock()?;
        policy.reload()?;
        Ok(policy)
    }
    pub fn begin(&mut self) -> Result<()> {
        self.lock()?;
        self.reload()
    }
    pub fn release(&mut self) {
        self.lock = None;
    }
    fn lock(&mut self) -> Result<()> {
        let parent = self.path.parent().ok_or("Invalid desktop state path")?;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)
            .map_err(|e| e.to_string())?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(format!("{}.lock", self.path.display()))
            .map_err(|e| e.to_string())?;
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        self.lock = Some(lock);
        Ok(())
    }
    pub fn reload(&mut self) -> Result<()> {
        if self.path.exists() {
            self.state = serde_json::from_slice(&fs::read(&self.path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        }
        if self.state["version"] != 1
            || !self.state["desktops"].is_object()
            || !self.state["assignments"].is_object()
        {
            return Err("Invalid desktop policy state".into());
        }
        if self.state.get("revision").is_none() {
            self.state["revision"] = json!(0);
        }
        if self.state.get("created_counter").is_none() {
            self.state["created_counter"] = json!(0);
        }
        Ok(())
    }
    pub fn save(&mut self) -> Result<()> {
        let revision = self.state["revision"].as_i64().unwrap_or(0) + 1;
        self.state["revision"] = json!(revision);
        let parent = self.path.parent().ok_or("Invalid desktop state path")?;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)
            .map_err(|e| e.to_string())?;
        let temporary = parent.join(format!(".spaces-{}", new_id()));
        let result = (|| -> Result<()> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temporary)
                .map_err(|e| e.to_string())?;
            serde_json::to_writer(&mut file, &self.state).map_err(|e| e.to_string())?;
            file.flush().map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            fs::rename(&temporary, &self.path).map_err(|e| e.to_string())?;
            File::open(parent)
                .and_then(|dir| dir.sync_all())
                .map_err(|e| e.to_string())
        })();
        let _ = fs::remove_file(&temporary);
        result
    }
    pub fn application(node: &Value) -> Option<String> {
        node["app_id"]
            .as_str()
            .filter(|v| !v.is_empty())
            .map(|v| format!("wayland:{v}"))
            .or_else(|| {
                node["window_properties"]["class"]
                    .as_str()
                    .filter(|v| !v.is_empty())
                    .map(|v| format!("x11:{v}"))
            })
    }
    pub fn display(output: &Value) -> Result<String> {
        display_policy::display_identity(output)
    }
}
mod assignment;
mod catalog;
mod membership;
mod reconcile;
mod sticky;
pub use membership::{membership, membership_reason, process_instance, windows};
pub use sticky::{reconcile_membership, reconcile_membership_observed};
pub mod display_policy;
#[cfg(test)]
mod tests;
pub mod transfer;
