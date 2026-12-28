use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
pub fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
pub fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
pub fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
pub fn read(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
pub fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(20);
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
        pause(50);
    }
}
pub fn wait_true(label: &str, mut probe: impl FnMut() -> Result<bool>) -> Result<()> {
    wait(label, || Ok(probe()?.then_some(())))
}
pub use isolation::private_session;
pub use options::Options;
pub use process::Managed;
use process::resolve;
pub struct Fixture {
    pub options: Options,
    pub vars: BTreeMap<String, String>,
    pub runtime: PathBuf,
    pub assets: PathBuf,
    pub qml: PathBuf,
    pub processes: Vec<Managed>,
}
impl Fixture {
    pub fn new(options: Options) -> Result<Self> {
        fs::create_dir(&options.output)?;
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let vars = environment::headless_environment(&options)?;
        let assets = PathBuf::from(
            vars.get("LUMEN_DESKTOP_ASSETS")
                .ok_or("Packaged assets missing")?,
        );
        let qml = if options.scenario != "session" {
            options.output.join("assets/shell")
        } else {
            options.output.join("fixture.qml")
        };
        let mut fixture = Self {
            options,
            vars,
            runtime,
            assets,
            qml,
            processes: Vec::new(),
        };
        if fixture.options.scenario != "session" {
            fixture.prepare_lifecycle()?;
        } else {
            fixture.prepare_session()?;
        }
        fixture.setup_compositor()?;
        Ok(fixture)
    }
    fn prepare_lifecycle(&mut self) -> Result<()> {
        let copied = self.options.output.join("assets");
        assets::copy_tree(&self.assets, &copied)?;
        let shell = copied.join("shell");
        self.call(
            "lumen-fixture-providers",
            &[
                "isolate",
                shell.to_str().unwrap(),
                self.options.output.to_str().unwrap(),
            ],
        )?;
        self.inject_probe(&shell)?;
        self.configure_appearance(&copied)?;
        self.install_helpers()?;
        self.install_applications()
    }
    pub fn ipc(&self, target: &str, method: &str, args: &[&str]) -> Result<String> {
        let mut words = vec![
            "-p",
            self.qml.to_str().ok_or("QML path UTF-8")?,
            "ipc",
            "call",
            target,
            method,
        ];
        words.extend_from_slice(args);
        self.call("quickshell", &words)
    }
    pub fn state(&self, target: &str, artifact: &str) -> Result<Value> {
        let value: Value = serde_json::from_str(&self.ipc(target, "status", &[])?)?;
        save(&self.options.output.join(artifact), &value)?;
        Ok(value)
    }
    pub fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub fn nodes(node: &Value, output: &mut Vec<Value>) {
        output.push(node.clone());
        for kind in ["nodes", "floating_nodes"] {
            if let Some(children) = node[kind].as_array() {
                for child in children {
                    Self::nodes(child, output);
                }
            }
        }
    }
}
pub fn first_file(root: &Path, prefix: &str, suffix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|item| item.ok().map(|item| item.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with(prefix) && !name.ends_with(suffix)
            })
        }))
}
mod assets;
mod environment;
mod isolation;
mod options;
mod process;
