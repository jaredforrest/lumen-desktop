//! Shared private Wayland session and RGB evidence helpers for display fixtures.
use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;
use walkdir::WalkDir;
pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn private_runtime_root() -> std::io::Result<TempDir> {
    // Qt local IPC reserves two bytes in sun_path. Keep framework-generated
    // socket suffixes independent of inherited CI/Nix TMPDIR path lengths.
    let root = tempfile::Builder::new().prefix("lni-").tempdir_in("/tmp")?;
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700))?;
    Ok(root)
}
#[cfg(test)]
mod runtime_tests {
    use super::*;
    use std::os::unix::{ffi::OsStrExt, net::UnixListener};
    #[test]
    fn private_runtime_reserves_qt_socket_suffix_and_retires_after_use() {
        let root = private_runtime_root().unwrap();
        let path = root.path().to_owned();
        assert_eq!(path.parent(), Some(Path::new("/tmp")));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let socket = path.join("quickshell/by-id/xxxxxxxxxxxxxxxx/ipc.sock");
        assert!(socket.as_os_str().as_bytes().len() <= 106);
        fs::create_dir_all(socket.parent().unwrap()).unwrap();
        let listener = UnixListener::bind(&socket).unwrap();
        drop(listener);
        drop(root);
        assert!(!path.exists());
    }
}
pub fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
pub fn ensure(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
pub fn s(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
pub fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
pub fn number(v: &Value, key: &str) -> Result<f64> {
    v[key]
        .as_f64()
        .ok_or_else(|| fail(format!("Missing numeric {key}: {v}")))
}
pub fn integer(v: &Value, key: &str) -> Result<i64> {
    number(v, key).map(|v| v as i64)
}
pub fn round(v: f64) -> i64 {
    v.round_ties_even() as i64
}
pub fn wait<T>(
    name: &str,
    seconds: u64,
    mut probe: impl FnMut() -> Result<Option<T>>,
) -> Result<T> {
    let until = Instant::now() + Duration::from_secs(seconds);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(v)) => return Ok(v),
            Ok(None) => {}
            Err(e) => last = e.to_string(),
        }
        if Instant::now() >= until {
            return Err(fail(format!("Timed out waiting for {name}: {last}")));
        }
        pause(50)
    }
}
pub fn parse_env0(bytes: &[u8]) -> BTreeMap<String, String> {
    bytes
        .split(|v| *v == 0)
        .filter_map(|part| {
            part.iter().position(|v| *v == b'=').map(|at| {
                (
                    String::from_utf8_lossy(&part[..at]).into_owned(),
                    String::from_utf8_lossy(&part[at + 1..]).into_owned(),
                )
            })
        })
        .collect()
}
pub fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for item in WalkDir::new(from).follow_links(false).min_depth(1) {
        let item = item?;
        let dest = to.join(item.path().strip_prefix(from)?);
        if item.file_type().is_dir() {
            fs::create_dir_all(&dest)?;
        } else if item.file_type().is_symlink() {
            symlink(fs::read_link(item.path())?, &dest)?;
        } else {
            fs::copy(item.path(), &dest)?;
        }
    }
    Ok(())
}
pub fn sha_file(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    hash.update(fs::read(path)?);
    Ok(format!("{:x}", hash.finalize()))
}
pub fn sha_bytes(bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(bytes);
    format!("{:x}", hash.finalize())
}
pub fn sha_assets(root: &Path) -> Result<Value> {
    let mut files = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(|v| v.ok())
        .filter(|v| v.file_type().is_file())
        .map(|v| v.path().to_owned())
        .collect::<Vec<_>>();
    files.sort();
    let mut map = serde_json::Map::new();
    for path in files {
        map.insert(s(path.strip_prefix(root)?), json!(sha_file(&path)?));
    }
    Ok(Value::Object(map))
}
use process::call_with_env;
struct Managed {
    child: Child,
    argv: Vec<String>,
}
pub struct Session {
    pub out: PathBuf,
    pub env: BTreeMap<String, String>,
    pub root: TempDir,
    pub sway: PathBuf,
    children: Vec<Managed>,
}
impl Session {
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.env.insert(key.into(), value.into());
    }
    pub fn set_many(&mut self, pairs: &[(&str, &str)]) {
        for (key, value) in pairs {
            self.set(key, *value);
        }
    }
}
pub use raster::Raster;
mod process;
mod raster;
mod session;
