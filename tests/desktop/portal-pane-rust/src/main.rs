//! Real offscreen permission pane against a private Rust PermissionStore provider.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
struct Options {
    launcher: PathBuf,
    assets: PathBuf,
    provider: PathBuf,
    inner: bool,
}
fn options() -> Result<Options> {
    let mut launcher = None;
    let mut assets = None;
    let mut provider = None;
    let mut inner = false;
    let mut arguments = env::args_os().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--inner") => inner = true,
            Some("--launcher") => {
                launcher = Some(PathBuf::from(
                    arguments.next().ok_or("Missing launcher path")?,
                ))
            }
            Some("--assets") => {
                assets = Some(PathBuf::from(
                    arguments.next().ok_or("Missing assets path")?,
                ))
            }
            Some("--provider") => {
                provider = Some(PathBuf::from(
                    arguments.next().ok_or("Missing provider path")?,
                ))
            }
            _ => return Err(fail("Unknown permission pane fixture option")),
        }
    }
    Ok(Options {
        launcher: launcher.ok_or("Missing shell launcher")?,
        assets: assets.ok_or("Missing desktop assets")?,
        provider: provider.ok_or("Missing Rust permission provider")?,
        inner,
    })
}
use environment::{private_environment, shell_environment};
struct Provider(Child);
impl Drop for Provider {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            // SAFETY: this guard owns the spawned provider and has not reaped
            // its positive PID. A failed status check never triggers a signal.
            unsafe {
                libc::kill(self.0.id() as i32, libc::SIGTERM);
            }
        }
        let _ = self.0.wait();
    }
}
fn wait_for_provider(provider: &mut Child, ready: &Path) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ready.exists() {
        if let Some(status) = provider.try_wait()? {
            return Err(fail(format!(
                "Permission provider exited before readiness: {status}"
            )));
        }
        if Instant::now() >= deadline {
            return Err(fail("Permission provider did not become ready"));
        }
        thread::sleep(Duration::from_millis(30));
    }
    Ok(())
}
fn run_inner(options: &Options) -> Result<()> {
    let private = tempfile::tempdir()?;
    let root = private.path();
    let ready = root.join("ready");
    let environment = shell_environment(&options.launcher)?;
    let provider_log = File::create(root.join("provider.log"))?;
    let mut provider = Provider(
        Command::new(&options.provider)
            .args(["--ready", ready.to_str().ok_or("Invalid ready path")?])
            .env_clear()
            .envs(&environment)
            .stdout(Stdio::from(provider_log.try_clone()?))
            .stderr(Stdio::from(provider_log))
            .spawn()?,
    );
    wait_for_provider(&mut provider.0, &ready)?;
    let (environment, fixture) = pane::install(options, root, environment)?;
    let (qml_log, status) = pane::launch(root, &environment, &fixture)?;
    pane::verify(&qml_log, &status)
}
fn run_outer(options: &Options) -> Result<()> {
    let private = tempfile::tempdir()?;
    let root = private.path();
    let config = root.join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth><policy \
                context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow \
                own=\"*\"/></policy></busconfig>",
            root.display()
        ),
    )?;
    let mut command = Command::new("dbus-run-session");
    command
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    command
        .args(["--inner", "--launcher"])
        .arg(&options.launcher)
        .arg("--assets")
        .arg(&options.assets)
        .arg("--provider")
        .arg(&options.provider);
    command.env_clear().envs(private_environment(root));
    let output = command.output()?;
    if !output.status.success() {
        return Err(fail(format!(
            "Private permission pane failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    print!("{}", String::from_utf8_lossy(&output.stdout));
    Ok(())
}
fn main() {
    let result = options().and_then(|options| {
        if options.inner {
            run_inner(&options)
        } else {
            run_outer(&options)
        }
    });
    if let Err(error) = result {
        eprintln!("portal pane: {error}");
        std::process::exit(1);
    }
}
mod environment;
mod pane;
