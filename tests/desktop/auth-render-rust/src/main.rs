//! Private greeter IPC, session-lock authentication, and shared visual QA.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;
use walkdir::WalkDir;
type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
fn fail(message: impl Into<String>) -> Box<dyn Error + Send + Sync> {
    message.into().into()
}
fn require(value: bool, message: impl Into<String>) -> Result<()> {
    if value { Ok(()) } else { Err(fail(message)) }
}
fn path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Timed out waiting for {label}: {last}")));
        }
        thread::sleep(Duration::from_millis(150));
    }
}
#[derive(Default)]
struct Options {
    source: Option<PathBuf>,
    assets: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    font_config: Option<PathBuf>,
    lock_wrapper: Option<PathBuf>,
    output: Option<PathBuf>,
    inside: bool,
    startup_timing: bool,
    greeter_startup: bool,
    system_sway_fonts: bool,
    quickshell: Option<PathBuf>,
}
fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for entry in WalkDir::new(source).min_depth(1) {
        let entry = entry?;
        let destination = target.join(entry.path().strip_prefix(source)?);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&destination)?;
        } else if entry.file_type().is_file() {
            fs::copy(entry.path(), &destination)?;
        }
    }
    Ok(())
}
fn parse_env0(bytes: &[u8]) -> BTreeMap<String, String> {
    bytes
        .split(|byte| *byte == 0)
        .filter_map(|chunk| {
            let index = chunk.iter().position(|byte| *byte == b'=')?;
            Some((
                String::from_utf8_lossy(&chunk[..index]).into_owned(),
                String::from_utf8_lossy(&chunk[index + 1..]).into_owned(),
            ))
        })
        .collect()
}
struct Fixture {
    out: PathBuf,
    runtime: PathBuf,
    env: BTreeMap<String, String>,
    children: Vec<Child>,
}
use greetd::serve_greetd;
use images::same_layout;
use images::unique_pixels;
use isolation::outer;
fn inner(options: &Options) -> Result<()> {
    if options.greeter_startup {
        return greeter_startup(options);
    }
    let out = options.output.as_ref().unwrap();
    let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
    let assets = runtime::auth_assets(options, out)?;
    let mut f = runtime::environment(options, out, runtime)?;
    runtime::start_sway(options, out, &mut f)?;
    let (requests, server) = greetd::mock_greetd(options, &mut f)?;
    let (greeter, mut checks) = workflows::login(options, out, &assets, &mut f, &requests)?;
    workflows::previews(out, &assets, &mut f, &mut checks)?;
    workflows::lock_screen(options, out, &assets, &mut f, &mut checks)?;
    workflows::results(out, &requests, &mut checks)?;
    f.stop(greeter)?;
    drop(f);
    server
        .join()
        .map_err(|_| fail("Greetd server panicked"))??;
    Ok(())
}
fn shell_quote(value: &Path) -> String {
    format!("'{}'", path(value).replace('\'', "'\\''"))
}
#[test]
fn compositor_command_keeps_metacharacters_literal() {
    let value = Path::new("/tmp/a'\"$(printf substituted)\nend");
    let output = Command::new("bash")
        .args(["-c", &format!("printf %s {}", shell_quote(value))])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, path(value).as_bytes());
}
fn greeter_startup(options: &Options) -> Result<()> {
    let out = options.output.as_ref().unwrap();
    let (runtime, base) = startup::prepare(options)?;
    let (mut f, server) = startup::private_environment(out, runtime, base)?;
    let client = options.quickshell.as_ref().unwrap();
    let conf = startup::config(options, out, client)?;
    let started = Instant::now();
    let deadline = started + Duration::from_secs(20);
    let address = probe::address(&mut f)?;
    probe::registry(&mut f, deadline, &address)?;
    let (compositor_offset_ms, compositor) =
        probe::compositor(options, &mut f, &conf, started, deadline)?;
    probe::focused(out, &mut f, deadline, compositor)?;
    let prompt_ms = started.elapsed().as_secs_f64() * 1000.0;
    probe::accessible(&mut f, deadline, &address)?;
    let joint_ms = started.elapsed().as_secs_f64() * 1000.0;
    f.screenshot("first-prompt.png")?;
    require(
        unique_pixels(&out.join("first-prompt.png"))? > 100,
        "Prompt frame empty",
    )?;
    save(
        &out.join("startup-result.json"),
        &json!({"passed":true, "prompt_upper_ms":prompt_ms, "prompt_and_a11y_upper_ms":joint_ms,
        "observation_poll_ms":5, "compositor_offset_ms":compositor_offset_ms, "a11y_application_exposed":true,
        "quickshell":client, "assets":options.assets, "system_sway_fonts":options.system_sway_fonts,
        "scope":"Private headless compositor through focused prompt plus real accessibility bus; excludes PAM, logind, \
            physical scanout and greeter's outer launcher."}),
    )?;
    f.stop(compositor)?;
    drop(f);
    server
        .join()
        .map_err(|_| fail("Greetd server panicked"))??;
    println!("{}", out.join("startup-result.json").display());
    Ok(())
}
fn main() -> Result<()> {
    let options = Options::parse()?;
    if options.inside {
        inner(&options)
    } else {
        outer(&options)
    }
}
mod arguments;
mod fixture;
mod greetd;
mod images;
mod isolation;
mod lock;
mod login;
mod preview;
mod probe;
mod runtime;
mod startup;
mod workflows;

struct PamFiles<'a> {
    pamdir: &'a Path,
    pam: &'a Path,
    lockfile: &'a Path,
}

#[path = "../../fixture-support/new_session.rs"]
mod new_session;
#[path = "../../fixture-support/checked_group.rs"]
mod checked_group;
