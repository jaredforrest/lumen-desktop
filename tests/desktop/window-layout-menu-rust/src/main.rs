//! Run the packaged layout menu against a private headless compositor.
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    output: PathBuf,
    corner_preview: bool,
    hardware_preview: bool,
}
fn options() -> Result<Options> {
    let mut launcher = None;
    let mut sway = None;
    let mut output = None;
    let mut corner_preview = false;
    let mut hardware_preview = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => sway = Some(PathBuf::from(args.next().ok_or("Missing compositor")?)),
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("Missing output")?)),
            Some("--corner-preview") => corner_preview = true,
            Some("--hardware-preview") => hardware_preview = true,
            _ => return Err(fail("Unknown layout-menu fixture option")),
        }
    }
    Ok(Options {
        launcher: launcher.ok_or("--launcher required")?,
        sway: sway.ok_or("--sway required")?,
        output: output.ok_or("--output required")?,
        corner_preview,
        hardware_preview,
    })
}
use environment::program;
struct Managed(Child);
impl Managed {
    fn wait(&mut self, seconds: u64) -> Result<std::process::ExitStatus> {
        let until = Instant::now() + Duration::from_secs(seconds);
        loop {
            if let Some(status) = self.0.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= until {
                return Err(fail("Owned process did not exit"));
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}
impl Drop for Managed {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}
struct PrivateRoot(PathBuf);
impl PrivateRoot {
    fn new() -> Result<Self> {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        // UNIX socket names must remain short even when CI's TMPDIR is nested.
        let path = Path::new("/tmp").join(format!("lml-{}-{nonce}", std::process::id()));
        fs::create_dir(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        Ok(Self(path))
    }
}
use session::start_bus;
impl Drop for PrivateRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
use session::wait_display;
fn run(options: Options) -> Result<()> {
    let (launcher, sway_binary, output) = environment::paths(&options)?;
    let private = PrivateRoot::new()?;
    let mut values = environment::variables(&launcher, &private)?;
    let mut bus = desktop::bus(&output, &mut values)?;
    let sway_config = desktop::configure(&options, &output, &mut values)?;
    let mut sway = desktop::compositor(&sway_binary, &output, &mut values, &sway_config)?;
    desktop::connect(&mut values)?;
    let result = scene::run(&options, &output, &values)?;
    scene::report(&options, &output, &result)?;
    sway.0.kill()?;
    sway.wait(5)?;
    bus.0.kill()?;
    bus.wait(5)?;
    println!("PASS packaged window layout menu");
    Ok(())
}
fn main() {
    if let Err(error) = options().and_then(run) {
        eprintln!("Window layout menu fixture: {error}");
        std::process::exit(1);
    }
}
mod desktop;
mod environment;
mod scene;
mod session;
#[cfg(test)]
mod tests;
