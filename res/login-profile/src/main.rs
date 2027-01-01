use serde_json::json;
use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, Write},
    net::TcpListener,
    os::unix::{
        fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

mod collector;
mod target;
mod samples;
use samples::{sample, threads};

fn private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}
fn claim(path: &Path) -> io::Result<bool> {
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
    {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}
fn clock() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: ts is a writable timespec for the monotonic clock sample.
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts);
    }
    ts.tv_sec as f64 + ts.tv_nsec as f64 / 1e9
}
fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
fn resources_capture(
    pid: u32,
    ready_file: &Path,
    directory: &Path,
    boot_id: &str,
    limit: Duration,
) -> io::Result<()> {
    private_dir(directory)?;
    if !claim(&directory.join("attempted"))? {
        return Ok(());
    }
    let mut samples = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(directory.join("samples.jsonl"))?;
    let mut metadata = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(directory.join("metadata.json"))?;
    writeln!(
        metadata,
        "{}",
        json!({"boot_id":boot_id,"system":fs::read_link("/run/current-system").ok(),"sway_pid":pid,
                "started_monotonic":clock(),"mode":"resources-only"})
    )?;
    let start = Instant::now();
    let mut ready = false;
    let mut count = 0;
    loop {
        let mut row = sample(pid, std::process::id());
        row["sway_threads"] = threads(pid);
        writeln!(samples, "{row}")?;
        count += 1;
        if read(ready_file).trim() == boot_id {
            ready = true;
            break;
        }
        if start.elapsed() >= limit || !Path::new(&format!("/proc/{pid}")).exists() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let mut result = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(directory.join("result.json"))?;
    writeln!(
        result,
        "{}",
        json!({"ready":ready,"samples":count,"finished_monotonic":clock()})
    )
}

fn resources(pid: u32, ready_file: &Path) -> io::Result<()> {
    // SAFETY: getuid takes no arguments and returns the real UID for the ownership check.
    if pid == 0 || fs::metadata(format!("/proc/{pid}"))?.uid() != unsafe { libc::getuid() } {
        return Err(io::Error::other(
            "Resource sampling requires an owned process",
        ));
    }
    let boot_id = read("/proc/sys/kernel/random/boot_id").trim().to_string();
    if boot_id.is_empty() {
        return Err(io::Error::other("Boot identity unavailable"));
    }
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    resources_capture(
        pid,
        ready_file,
        &state
            .join("lumen-desktop/login-resources-v1")
            .join(&boot_id),
        &boot_id,
        Duration::from_secs(8),
    )
}
fn launch(launcher: &str, profiler: &str, systemctl: &str) -> io::Result<()> {
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    let directory = state.join("lumen-desktop/login-profile-v1");
    let setup = (|| -> io::Result<Option<u16>> {
        private_dir(&directory)?;
        if !claim(&directory.join("attempted"))? {
            return Ok(None);
        }
        fs::write(directory.join("metadata.json"), json!({
            "boot_id":read("/proc/sys/kernel/random/boot_id").trim(),
            "system":fs::read_link("/run/current-system").ok(),
            "pid":std::process::id(), "started_monotonic":clock(),
            "features":"compiling,creating,binding,handlingsignal,javascript,scenegraph,painting"
        }).to_string())?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        drop(listener);
        Command::new(env::current_exe()?)
            .arg("collect")
            .arg(std::process::id().to_string())
            .arg(port.to_string())
            .arg(&directory)
            .arg(profiler)
            .arg(systemctl)
            .stdin(Stdio::null())
            .spawn()?;
        Ok(Some(port))
    })();
    let mut command = Command::new(launcher);
    match setup {
        Ok(Some(port)) => {
            command.env("QS_PROFILE_ONLY", "1").args([
                "--debug",
                &port.to_string(),
                "--waitfordebug",
            ]);
        }
        Err(e) => eprintln!("Login profiling unavailable; starting normally: {e}"),
        _ => (),
    }
    Err(command.exec())
}
fn main() {
    let args: Vec<String> = env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("resources") if args.len() == 4 => args[2]
            .parse::<u32>()
            .map_err(io::Error::other)
            .and_then(|pid| resources(pid, Path::new(&args[3]))),
        Some("launch") if args.len() == 5 => launch(&args[2], &args[3], &args[4]),
        Some("collect") if args.len() == 7 => args[2]
            .parse::<u32>()
            .map_err(io::Error::other)
            .and_then(|pid| collector::run(pid, &args)),
        _ => Err(io::Error::other("invalid login profiler arguments")),
    };
    if let Err(error) = result {
        eprintln!("Login profiler: {error}");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests;
