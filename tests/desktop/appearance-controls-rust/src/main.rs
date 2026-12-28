//! Private native appearance controls and dialog regression.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
fn wait(label: &str, mut condition: impl FnMut() -> Result<bool>) -> Result<()> {
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        if condition().unwrap_or(false) {
            return Ok(());
        }
        if Instant::now() >= until {
            return Err(fail(format!("Timed out: {label}")));
        }
        pause(75);
    }
}
fn unique_root() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    PathBuf::from("/tmp").join(format!("lqa-{}-{stamp}", std::process::id()))
}
#[derive(Clone)]
struct Options {
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    assets: Option<PathBuf>,
    inside: bool,
}
fn private_session() -> Result<()> {
    let root = unique_root();
    fs::create_dir_all(&root)?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    let mut command = Command::new("dbus-run-session");
    command.arg("--").arg(env::current_exe()?);
    command.args(env::args_os().skip(1)).arg("--inside");
    command.env("HOME", &root).env("XDG_RUNTIME_DIR", &root);
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        command.env_remove(key);
    }
    let status = command.status();
    let _ = fs::remove_dir_all(&root);
    require(status?.success(), "Private appearance fixture failed")
}
struct Process(Child);
impl Process {
    fn alive(&mut self) -> Result<bool> {
        Ok(self.0.try_wait()?.is_none())
    }
    fn stop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
        }
        let until = Instant::now() + Duration::from_secs(4);
        while self.0.try_wait().ok().flatten().is_none() {
            if Instant::now() >= until {
                unsafe {
                    libc::killpg(self.0.id() as i32, libc::SIGKILL);
                }
                break;
            }
            pause(30);
        }
        let _ = self.0.wait();
    }
}
struct Fixture {
    options: Options,
    env: BTreeMap<String, String>,
    qml: PathBuf,
    procs: Vec<Process>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for process in self.procs.iter_mut().rev() {
            process.stop();
        }
    }
}
fn make_png(path: &Path) -> Result<()> {
    let file = File::create(path)?;
    let mut encoder = png::Encoder::new(file, 800, 500);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let mut pixels = vec![0u8; 800 * 500 * 3];
    for pixel in pixels.chunks_exact_mut(3) {
        pixel.copy_from_slice(&[0, 122, 255]);
    }
    writer.write_image_data(&pixels)?;
    Ok(())
}
fn run(options: Options) -> Result<()> {
    let (mut env, assets, root) = setup::environment(&options)?;
    setup::configure(&options, &mut env)?;
    setup::fonts(&options, &mut env)?;
    let (docs, qml, sway_config) = setup::assets(&options, &assets)?;
    let mut fixture = Fixture {
        options,
        env,
        qml,
        procs: Vec::new(),
    };
    start(&root, &sway_config, &mut fixture)?;
    inspect(&docs, &fixture)?;
    views::report(&fixture)
}
fn main() -> Result<()> {
    let options = Options::parse()?;
    if options.inside {
        run(options)
    } else {
        private_session()
    }
}
mod arguments;
mod desktop;
mod fixture;
mod setup;
mod views;

fn start(
    root: &std::path::Path,
    sway_config: &std::path::Path,
    fixture: &mut Fixture,
) -> Result<()> {
    desktop::compositor(root, sway_config, fixture)?;
    desktop::shell(fixture)?;
    desktop::controls(fixture)?;
    desktop::prompt(fixture)?;
    desktop::confirmation(fixture)?;
    Ok(())
}

fn inspect(docs: &std::path::Path, fixture: &Fixture) -> Result<()> {
    views::help(fixture)?;
    views::stack(docs, fixture)?;
    views::preview(docs, fixture)?;
    views::info(fixture)?;
    views::theme(fixture)?;
    views::scale(fixture)?;
    Ok(())
}
