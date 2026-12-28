use crate::{
    Result, accessibility_dbus::BusProvider, fail, keyboard::PhysicalKeyboard,
    vault_artifacts::ArtifactSecrets,
};
use base64::Engine;
use lumen_application_isolation::provenance::{FrozenSource, digest};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs::{self, File},
    io::{Read, Write},
    os::unix::{
        fs::{PermissionsExt, symlink},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use zbus::blocking::{Connection, Proxy};
mod certificate;
mod client;
mod image;
mod options;
mod outer;
mod process;
mod services;
mod session;
pub use options::Options;
pub use outer::{dispatch, outer};
pub use session::inside;
pub fn ensure(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
pub fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
pub fn wait<T>(name: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(v)) => return Ok(v),
            Ok(None) => {}
            Err(e) => last = e.to_string(),
        }
        if Instant::now() >= end {
            return Err(fail(format!(
                "Private observation deadline: {name}: {last}"
            )));
        }
        pause(50);
    }
}
pub fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
pub struct Harness {
    pub o: Options,
    pub env: BTreeMap<String, String>,
    pub out: PathBuf,
    pub private: PathBuf,
    pub profile: PathBuf,
    pub bus: Connection,
    pub observer: Option<BusProvider>,
    pub keyboard: Option<PhysicalKeyboard>,
    pub guard: ArtifactSecrets,
    pub password: String,
    pub children: Vec<Child>,
    pub clients: Vec<u32>,
    pub logs: Vec<String>,
    pub remote_display: Option<String>,
    pub remote_ipc: Option<PathBuf>,
}
pub fn s(path: &Path) -> String {
    path.display().to_string()
}
pub fn nodes(tree: &Value) -> Vec<Value> {
    let mut result = vec![tree.clone()];
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = tree[key].as_array() {
            for child in children {
                result.extend(nodes(child));
            }
        }
    }
    result
}
impl Drop for Harness {
    fn drop(&mut self) {
        let _ = self.client_stop();
        if let Some(mut keyboard) = self.keyboard.take() {
            let _ = keyboard.close();
        }
        for index in (0..self.children.len()).rev() {
            let _ = self.stop(index);
        }
    }
}
