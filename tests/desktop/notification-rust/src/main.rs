//! Isolated native notification lock and recovery acceptance.
mod focus_presentation;
mod lock;
mod recovery;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zbus::blocking::{Connection, Proxy};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn path(value: &Path) -> String {
    value.to_string_lossy().into_owned()
}
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn read(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!(
                "Notification fixture timed out waiting for {label}: {last}"
            )));
        }
        pause(40);
    }
}
fn live_socket(path: &Path) -> bool {
    UnixStream::connect(path).is_ok()
}
fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        let kind = fs::symlink_metadata(&from)?.file_type();
        if kind.is_symlink() {
            symlink(fs::read_link(&from)?, &to)?;
        } else if kind.is_dir() {
            copy_tree(&from, &to)?;
        } else if kind.is_file() {
            fs::copy(&from, &to)?;
            let mut mode = fs::metadata(&to)?.permissions();
            mode.set_mode(mode.mode() | 0o200);
            fs::set_permissions(&to, mode)?;
        } else {
            return Err(fail(format!("Unsupported asset {}", from.display())));
        }
    }
    Ok(())
}
struct Children(Vec<Child>);
impl Children {
    fn launch(
        &mut self,
        command: &str,
        args: &[&str],
        envs: &BTreeMap<String, String>,
        log: &Path,
        piped: bool,
    ) -> Result<usize> {
        self.0.push(launch(command, args, envs, log, piped)?);
        Ok(self.0.len() - 1)
    }
    fn stop(&mut self, index: usize) -> Result<()> {
        let child = &mut self.0[index];
        if child.try_wait()?.is_none() {
            // SAFETY: This fixture created its own group and try_wait confirmed its leader is unreaped.
            unsafe {
                libc::killpg(child.id() as i32, libc::SIGTERM);
            }
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while child.try_wait()?.is_none() {
            if Instant::now() > deadline {
                // SAFETY: The same group leader is still unreaped at timeout and remains owned through wait.
                unsafe {
                    libc::killpg(child.id() as i32, libc::SIGKILL);
                }
                child.wait()?;
                break;
            }
            pause(25);
        }
        Ok(())
    }
    fn signal(&mut self, index: usize, signal: i32) {
        let child = &mut self.0[index];
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        // SAFETY: setsid made this unreaped child the leader of its private session.
        unsafe {
            libc::killpg(child.id() as i32, signal);
        }
    }
}
impl Drop for Children {
    fn drop(&mut self) {
        for index in (0..self.0.len()).rev() {
            let _ = self.stop(index);
        }
    }
}
struct Options {
    scenario: String,
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    lock_client: Option<PathBuf>,
    frame_tool: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
struct Fixture {
    options: Options,
    private: PathBuf,
    vars: BTreeMap<String, String>,
    assets: PathBuf,
    children: Children,
    connection: Connection,
    compositor: usize,
    server: usize,
    qml: PathBuf,
}
mod fixture;
mod options;
mod process;
mod setup;
use process::*;
type Environment = BTreeMap<String, String>;
fn main() -> Result<()> {
    let arguments: Vec<String> = env::args().collect();
    if arguments.get(1).is_some_and(|value| value == "producer") {
        return recovery::producer(arguments.get(2).ok_or("Missing producer label")?);
    }
    let options = Options::parse()?;
    if !options.inside {
        fs::create_dir(&options.output)?;
        let private = private_dir()?;
        let bus = private.join("bus.conf");
        fs::write(
            &bus,
            format!(
                "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                    own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
                private.display()
            ),
        )?;
        let mut command = Command::new("dbus-run-session");
        command
            .arg(format!("--config-file={}", bus.display()))
            .arg("--")
            .arg(env::current_exe()?)
            .args(options.arguments())
            .env("LUMEN_TEST_PRIVATE_ROOT", &private);
        let status = command.status();
        let cleanup = fs::remove_dir_all(&private);
        cleanup?;
        return require(status?.success(), "Notification native fixture failed");
    }
    let mut fixture = Fixture::new(options)?;
    match fixture.options.scenario.as_str() {
        "lock" => lock::run(&mut fixture),
        "recovery" => recovery::run(&mut fixture),
        "focus-presentation" => focus_presentation::run(&mut fixture),
        _ => Err(fail("Unknown scenario")),
    }
}
