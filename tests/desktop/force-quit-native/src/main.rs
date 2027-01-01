//! Light/dark Force Quit surface and physical Escape acceptance on private Wayland.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Environment = BTreeMap<String, String>;
mod acceptance;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}

struct Options {
    sway: PathBuf,
    wtype: PathBuf,
    source: PathBuf,
    output: PathBuf,
    inside: bool,
    acceptance: bool,
    broker: Option<PathBuf>,
    effects: bool,
    software_driver: Option<PathBuf>,
    keyboard: Option<PathBuf>,
}
mod environment;
use environment::environment;
mod options;
use options::options;
mod dialog;
use dialog::inside;
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(Some(value)) = probe() {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Private Force Quit {label} timed out")));
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn first_match(folder: &Path, prefix: &str, suffix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(folder)?
        .filter_map(|row| row.ok().map(|item| item.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with(prefix) && name.ends_with(suffix)
            })
        }))
}

fn spawn(
    program: &Path,
    args: &[&str],
    envs: &BTreeMap<String, String>,
    log: &Path,
) -> Result<Child> {
    let output = File::create(log)?;
    Ok(Command::new(program)
        .args(args)
        .env_clear()
        .envs(envs)
        .process_group(0)
        .stdout(Stdio::from(output.try_clone()?))
        .stderr(Stdio::from(output))
        .spawn()?)
}

fn call(program: &Path, args: &[&str], envs: &BTreeMap<String, String>) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .env_clear()
        .envs(envs)
        .output()?;
    if !output.status.success() {
        return Err(fail(format!(
            "{} failed: {}",
            program.display(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn status(fixture: &Path, envs: &BTreeMap<String, String>) -> Result<Value> {
    Ok(serde_json::from_str(&call(
        Path::new("quickshell"),
        &[
            "-p",
            fixture.to_str().ok_or("Invalid fixture path")?,
            "ipc",
            "call",
            "fixture",
            "status",
        ],
        envs,
    )?)?)
}

fn stop(children: &mut [Child]) {
    for child in children.iter_mut().rev() {
        if child.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGTERM);
            }
        }
    }
    for child in children.iter_mut() {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if child.try_wait().ok().flatten().is_some() {
                break;
            }
            if Instant::now() >= deadline {
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGKILL);
                }
                let _ = child.wait();
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn main_inner() -> Result<i32> {
    let options = options()?;
    if options.inside {
        inside(options)?;
        return Ok(0);
    }
    let mut child = Command::new(env!("LUMEN_DBUS_RUN_SESSION"));
    child
        .arg("--")
        .arg(env::current_exe()?)
        .arg("--sway")
        .arg(&options.sway)
        .arg("--wtype")
        .arg(&options.wtype);
    child
        .arg("--shell-source")
        .arg(&options.source)
        .arg("--output")
        .arg(&options.output)
        .arg("--inside");
    if options.acceptance {
        child.arg("--acceptance");
    }
    if let Some(broker) = options.broker {
        child.arg("--broker").arg(broker);
    }
    if options.effects {
        child.arg("--effects");
    }
    if let Some(software_driver) = options.software_driver {
        child.arg("--software-driver").arg(software_driver);
    }
    if let Some(keyboard) = options.keyboard {
        child.arg("--keyboard").arg(keyboard);
    }
    Ok(child.status()?.code().unwrap_or(1))
}
fn main() {
    match main_inner() {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("Force Quit native fixture: {error}");
            std::process::exit(1)
        }
    }
}

#[cfg(test)]
mod bus_tests;
