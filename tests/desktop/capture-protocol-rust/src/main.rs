//! Real PipeWire capture observation in the disposable application boundary.
use serde_json::{Value, json};
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const CONFIG: &str = "context.properties = { core.daemon = true core.name = capture-fixture support.dbus = false }\n\
context.spa-libs = { audio.convert.* = audioconvert/libspa-audioconvert audio.adapt = audioconvert/libspa-audioconvert support.* = support/libspa-support audiotestsrc = audiotestsrc/libspa-audiotestsrc }\n\
context.modules = [ { name = libpipewire-module-protocol-native } { name = libpipewire-module-metadata } { name = libpipewire-module-spa-node-factory } { name = libpipewire-module-client-node } { name = libpipewire-module-access } { name = libpipewire-module-adapter } { name = libpipewire-module-link-factory } ]\n\
context.objects = [ { factory = spa-node-factory args = { factory.name = support.node.driver node.name = Synthetic-Driver node.group = pipewire.dummy priority.driver = 20000 } } ]\n";
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(fail(message))
    }
}
fn executable(name: &str) -> Result<PathBuf> {
    env::split_paths(&env::var_os("PATH").ok_or("PATH missing")?)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| fail(format!("Missing executable: {name}")))
}
fn immutable(path: &Path, label: &str) -> Result<PathBuf> {
    let canonical = fs::canonicalize(path)?;
    require(
        canonical.starts_with("/nix/store"),
        &format!("Pinned immutable {label} required"),
    )?;
    Ok(canonical)
}
struct Options {
    pipewire: PathBuf,
    observer: PathBuf,
    output: Option<PathBuf>,
    parent_net: Option<String>,
    inside: bool,
}
use protocol::tool;
use session::{options, outer};
fn wait_for<T>(description: &str, mut attempt: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Some(value) = attempt()? {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Timed out: {description}")));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        unsafe { libc::killpg(self.0.id() as i32, libc::SIGTERM) };
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if self.0.try_wait().ok().flatten().is_some() {
                break;
            }
            if Instant::now() >= deadline {
                let _ = self.0.kill();
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        let _ = self.0.wait();
    }
}
fn inner(options: &Options) -> Result<()> {
    session::isolation(options)?;
    let output = Path::new("/artifacts");
    let runtime = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR missing")?);
    let config = output.join("pipewire.conf");
    fs::write(&config, CONFIG)?;
    let log = File::create(output.join("server.log"))?;
    let server = Command::new(options.pipewire.join("pipewire"))
        .arg("-c")
        .arg(&config)
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .env("PIPEWIRE_REMOTE", "capture-fixture")
        .env("PIPEWIRE_RUNTIME_DIR", &runtime)
        .process_group(0)
        .spawn()?;
    let _server = Server(server);
    wait_for("Private PipeWire socket", || {
        Ok(fs::metadata(runtime.join("capture-fixture"))
            .map(|metadata| metadata.file_type().is_socket())
            .unwrap_or(false)
            .then_some(()))
    })?;
    protocol::baseline(options)?;
    protocol::nodes(options, output)?;
    let (active, cleared) = observe(options)?;
    let result = json!({
        "passed": true,
        "checks": [
            "Private real PipeWire graph starts without capture",
            "Synthetic linked capture is observed through actual pw-dump",
            "Actual unlink retires observation"
        ],
        "active": active,
        "cleared": cleared,
        "scope": "Synthetic graph in isolated non-root namespaces with no hardware or host PipeWire; not \
            camera/microphone/portal/hardware acceptance"
    });
    fs::write(
        output.join("result.json"),
        format!("{}\n", serde_json::to_string_pretty(&result)?),
    )?;
    Ok(())
}
fn main() {
    let result = options().and_then(|options| {
        if options.inside {
            inner(&options)
        } else {
            outer(&options)
        }
    });
    if let Err(error) = result {
        eprintln!("capture protocol: {error}");
        std::process::exit(1);
    }
}
mod protocol;
mod session;

fn observe(options: &Options) -> Result<(Value, Value)> {
    let outputs = tool(options, "pw-link", &["-o"])?;
    let inputs = tool(options, "pw-link", &["-i"])?;
    let source = outputs
        .lines()
        .find(|port| port.starts_with("synthetic-source:"))
        .ok_or("Synthetic source port missing")?;
    let target = inputs
        .lines()
        .find(|port| port.starts_with("synthetic-capture:"))
        .ok_or("Synthetic capture port missing")?;
    tool(options, "pw-link", &[source, target])?;
    let active = protocol::linked(options)?;
    let cleared = protocol::unlink(options, source, target)?;
    Ok((active, cleared))
}
