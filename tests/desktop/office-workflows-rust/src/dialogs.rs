//! Explicit private standard chooser providers for installed application fixtures.
use crate::{Result, ensure, error};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

fn immutable_file(path: &str) -> Result<PathBuf> {
    let resolved = Path::new(path).canonicalize()?;
    ensure(
        resolved.starts_with("/nix/store") && resolved.is_file(),
        "Chooser provider must be immutable",
    )?;
    Ok(resolved)
}
fn immutable_dir(path: &str) -> Result<PathBuf> {
    let resolved = Path::new(path).canonicalize()?;
    ensure(
        resolved.starts_with("/nix/store") && resolved.is_dir(),
        "Chooser data must be immutable",
    )?;
    Ok(resolved)
}
fn digest(path: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}
fn wait(label: &str, mut probe: impl FnMut() -> Result<bool>) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if probe().unwrap_or(false) {
            return Ok(());
        }
        if Instant::now() >= end {
            return Err(error(format!("Timed out: {label}")));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
fn launch(
    path: &Path,
    args: &[String],
    label: &str,
    output: &Path,
    environment: &BTreeMap<String, String>,
) -> Result<Child> {
    let log = File::create(output.join(format!("{label}.log")))?;
    Ok(Command::new(path)
        .args(args)
        .env_clear()
        .envs(environment)
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()?)
}
pub struct Chooser {
    pub facts: Value,
    children: Vec<Child>,
}
impl Drop for Chooser {
    fn drop(&mut self) {
        for child in self.children.iter_mut().rev() {
            if child.try_wait().ok().flatten().is_none() {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
    }
}
mod setup;
pub fn start(
    environment: &mut BTreeMap<String, String>,
    manifest: &Path,
    output: &Path,
) -> Result<Chooser> {
    let manifest = immutable_file(manifest.to_str().ok_or("Manifest path")?)?;
    let tools: Value = serde_json::from_slice(&fs::read(&manifest)?)?;
    let mut providers = serde_json::Map::new();
    let mut binaries = BTreeMap::new();
    for key in ["bus", "portal", "backend"] {
        let path = immutable_file(tools[key].as_str().ok_or("Chooser binary missing")?)?;
        providers.insert(key.into(), json!({"path":path,"sha256":digest(&path)?}));
        binaries.insert(key, path);
    }
    let data = immutable_dir(
        tools["backendData"]
            .as_str()
            .ok_or("Chooser data missing")?,
    )?;
    let address = "unix:path=/run/fixture/chooser-bus";
    let bus_config = setup::configure_bus(environment, address)?;
    let mut facts = json!({"manifest":manifest,"sha256":digest(&manifest)?,"providers":providers});
    let mut children = Vec::new();
    children.push(launch(
        &binaries["bus"],
        &[
            "--nofork".into(),
            format!("--config-file={}", bus_config.display()),
        ],
        "chooser-bus",
        output,
        environment,
    )?);
    wait("owned chooser bus", || {
        Ok(fs::metadata("/run/fixture/chooser-bus")
            .is_ok_and(|metadata| metadata.file_type().is_socket()))
    })?;
    setup::configure_desktop(environment, address, data, &tools)?;
    setup::start_providers(address, &binaries, output, environment, &mut children)?;
    facts["backendPid"] = json!(children[1].id());
    facts["address"] = json!(address);
    facts["activation"] = json!(false);
    facts["systemBus"] = json!(environment.get("DBUS_SYSTEM_BUS_ADDRESS"));
    Ok(Chooser { facts, children })
}
