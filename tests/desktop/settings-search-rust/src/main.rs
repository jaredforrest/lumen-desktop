//! Physical settings search against the installed scene in a private compositor.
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

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn ensure(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= end {
            return Err(fail(format!("Timed out: {label}: {last}")));
        }
        thread::sleep(Duration::from_millis(30));
    }
}
fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
fn immutable_path(path: &Path, label: &str) -> Result<PathBuf> {
    let canonical = path
        .canonicalize()
        .map_err(|error| fail(format!("Resolve {label} {}: {error}", path.display())))?;
    ensure(
        canonical.starts_with("/nix/store/"),
        format!("Unpinned {label}: {}", path.display()),
    )?;
    Ok(canonical)
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn digest(path: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let target = to.join(entry.file_name());
        let kind = fs::symlink_metadata(&source)?.file_type();
        if kind.is_symlink() {
            symlink(fs::read_link(&source)?, &target)?;
        } else if kind.is_dir() {
            copy_tree(&source, &target)?;
        } else if kind.is_file() {
            fs::copy(&source, &target)?;
            let mut mode = fs::metadata(&target)?.permissions();
            mode.set_mode(mode.mode() | 0o200);
            fs::set_permissions(&target, mode)?;
        } else {
            return Err(fail(format!("Unsupported asset: {}", source.display())));
        }
    }
    Ok(())
}
fn first(root: &Path, prefix: &str, suffix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|entry| entry.ok().map(|item| item.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with(prefix) && !name.ends_with(suffix)
            })
        }))
}
struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    output: PathBuf,
    effects: bool,
    inside: bool,
    revision: String,
    parent_net: String,
    egl: Option<PathBuf>,
}
struct Managed(Child);
struct Driver {
    vars: BTreeMap<String, String>,
    out: PathBuf,
    qml: PathBuf,
    shell_pid: u32,
}
mod checks;
mod driver;
mod interaction;
mod options;
mod process;
mod provenance;
mod session;
mod setup;
use options::options;
use process::*;
use session::*;
use setup::inner;
type Environment = BTreeMap<String, String>;
fn main() -> Result<()> {
    let opt = options()?;
    if opt.inside { inner(&opt) } else { outer(&opt) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn artifact_symlink_is_replaced_by_namespace_visible_store_path() {
        let root = env::temp_dir().join(format!("lumen-settings-path-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let link = root.join("artifact-tool");
        let executable = Path::new(env!("LUMEN_SETTINGS_SEARCH_GRIM"));
        symlink(executable, &link).unwrap();
        let result = immutable_path(&link, "test tool").unwrap();
        assert_eq!(result, executable.canonicalize().unwrap());
        assert!(result.starts_with("/nix/store"));
        assert_ne!(result, link);
        let local = root.join("local-tool");
        fs::write(&local, "untrusted").unwrap();
        assert!(
            immutable_path(&local, "test tool")
                .unwrap_err()
                .to_string()
                .contains("Unpinned")
        );
        assert!(
            immutable_path(&root.join("absent"), "missing launcher")
                .unwrap_err()
                .to_string()
                .contains("Resolve missing launcher")
        );
        fs::remove_file(link).unwrap();
        fs::remove_file(local).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
