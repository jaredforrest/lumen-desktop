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

struct Profiler(std::process::Child);
impl std::ops::Deref for Profiler {
    type Target = std::process::Child;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl std::ops::DerefMut for Profiler {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
impl Drop for Profiler {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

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
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts);
    }
    ts.tv_sec as f64 + ts.tv_nsec as f64 / 1e9
}
fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
fn threads(pid: u32) -> serde_json::Value {
    let mut rows = serde_json::Map::new();
    let mut truncated = false;
    if let Ok(entries) = fs::read_dir(format!("/proc/{pid}/task")) {
        for (index, entry) in entries.flatten().enumerate() {
            if index == 64 { truncated = true; break; }
            rows.insert(entry.file_name().to_string_lossy().into_owned(), json!({
                "stat":read(entry.path().join("stat")),
                "schedstat":read(entry.path().join("schedstat")),
            }));
        }
    }
    json!({"rows":rows,"truncated":truncated})
}
fn sample(pid: u32, profiler_pid: u32) -> serde_json::Value {
    let mut services = serde_json::Map::new();
    // Read counters directly: spawning systemctl repeatedly distorts the workload.
    if let Ok(entries) = fs::read_dir(format!(
        "/sys/fs/cgroup/user.slice/user-{}.slice/user@{}.service",
        unsafe { libc::getuid() },
        unsafe { libc::getuid() }
    )) {
        for entry in entries.flatten() {
            if let Ok(children) = fs::read_dir(entry.path()) {
                for child in children.flatten() {
                    let cpu = read(child.path().join("cpu.stat"));
                    if !cpu.is_empty() {
                        services
                            .insert(child.file_name().to_string_lossy().into_owned(), json!(cpu));
                    }
                }
            }
        }
    }
    let mut system_services = serde_json::Map::new();
    if let Ok(entries) = fs::read_dir("/sys/fs/cgroup/system.slice") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".service") {
                let cpu = read(entry.path().join("cpu.stat"));
                if !cpu.is_empty() { system_services.insert(name, json!(cpu)); }
            }
        }
    }
    let mut processes = serde_json::Map::new();
    let uid = unsafe { libc::getuid() };
    for unit in ["lumen-desktop-shell.service", "wireplumber.service", "airpods-companion.service"] {
        let group = format!("/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/app.slice/{unit}");
        for pid in read(Path::new(&group).join("cgroup.procs")).split_whitespace().filter_map(|v| v.parse::<u32>().ok()) {
            processes.insert(format!("{unit}/{pid}"), json!({
                "stat":read(format!("/proc/{pid}/stat")),
                "schedstat":read(format!("/proc/{pid}/schedstat")),
                "io":read(format!("/proc/{pid}/io")),
                "threads":threads(pid),
            }));
        }
    }
    json!({"monotonic":clock(), "shell_stat":read(format!("/proc/{pid}/stat")), "shell_schedstat":read(format!("/proc/{pid}/schedstat")), "profiler_stat":read(format!("/proc/{profiler_pid}/stat")), "services":services, "system_services":system_services, "processes":processes, "cpu_pressure":read("/proc/pressure/cpu"), "io_pressure":read("/proc/pressure/io"), "energy_preference":read("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference")})
}

fn resources_capture(pid: u32, ready_file: &Path, directory: &Path, boot_id: &str, limit: Duration) -> io::Result<()> {
    private_dir(directory)?;
    if !claim(&directory.join("attempted"))? { return Ok(()); }
    let mut samples = OpenOptions::new().write(true).create_new(true).mode(0o600).open(directory.join("samples.jsonl"))?;
    let mut metadata = OpenOptions::new().write(true).create_new(true).mode(0o600).open(directory.join("metadata.json"))?;
    writeln!(metadata, "{}", json!({"boot_id":boot_id,"system":fs::read_link("/run/current-system").ok(),"sway_pid":pid,"started_monotonic":clock(),"mode":"resources-only"}))?;
    let start = Instant::now();
    let mut ready = false;
    let mut count = 0;
    loop {
        let mut row = sample(pid, std::process::id());
        row["sway_threads"] = threads(pid);
        writeln!(samples, "{row}")?;
        count += 1;
        if read(ready_file).trim() == boot_id { ready = true; break; }
        if start.elapsed() >= limit || !Path::new(&format!("/proc/{pid}")).exists() { break; }
        thread::sleep(Duration::from_millis(100));
    }
    let mut result = OpenOptions::new().write(true).create_new(true).mode(0o600).open(directory.join("result.json"))?;
    writeln!(result, "{}", json!({"ready":ready,"samples":count,"finished_monotonic":clock()}))
}

fn resources(pid: u32, ready_file: &Path) -> io::Result<()> {
    if pid == 0 || fs::metadata(format!("/proc/{pid}"))?.uid() != unsafe { libc::getuid() } {
        return Err(io::Error::other("Resource sampling requires an owned process"));
    }
    let boot_id = read("/proc/sys/kernel/random/boot_id").trim().to_string();
    if boot_id.is_empty() { return Err(io::Error::other("Boot identity unavailable")); }
    let state = env::var_os("XDG_STATE_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    resources_capture(pid, ready_file, &state.join("lumen-desktop/login-resources-v1").join(&boot_id), &boot_id, Duration::from_secs(8))
}
fn collect(
    pid: u32,
    port: &str,
    directory: &Path,
    profiler: &str,
    systemctl: &str,
) -> io::Result<()> {
    let log = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(directory.join("profiler.log"))?;
    let mut samples = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(directory.join("samples.jsonl"))?;
    let trace = directory.join("shell.qtd");
    let mut child = Profiler(
        Command::new(profiler)
            .args([
                "--attach",
                "127.0.0.1",
                "--port",
                port,
                "--interactive",
                "--record",
                "on",
                "--include",
                "compiling,creating,binding,handlingsignal,javascript,scenegraph,painting",
                "--output",
            ])
            .arg(&trace)
            .stdin(Stdio::piped())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?,
    );
    let start = Instant::now();
    let runtime = PathBuf::from(
        env::var_os("XDG_RUNTIME_DIR")
            .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR missing"))?,
    );
    let ipc = runtime.join(format!("quickshell/by-pid/{pid}/ipc.sock"));
    let mut ready = false;
    while start.elapsed() < Duration::from_secs(15) {
        writeln!(samples, "{}", sample(pid, child.id()))?;
        if !Path::new(&format!("/proc/{pid}")).exists() {
            break;
        }
        if start.elapsed() > Duration::from_secs(1)
            && Command::new(systemctl)
                .args([
                    "--user",
                    "is-active",
                    "--quiet",
                    "lumen-desktop-ready.service",
                ])
                .status()?
                .success()
        {
            ready = true;
            thread::sleep(Duration::from_millis(300));
            break;
        }
        if child.try_wait()?.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }
    if let Some(input) = child.stdin.as_mut() {
        let _ = input.write_all(b"flush\n");
    }
    let flush_start = Instant::now();
    while flush_start.elapsed() < Duration::from_secs(8) {
        if read(&trace).trim_end().ends_with("</trace>") || child.try_wait()?.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    if let Some(input) = child.stdin.as_mut() {
        let _ = input.write_all(b"quit\n");
    }
    thread::sleep(Duration::from_millis(200));
    if child.try_wait()?.is_none() {
        let _ = child.kill();
    }
    let _ = child.wait();
    // Upstream creates IPC only after WaitForClient returns. Stop the sole
    // profiler first; restart only a shell that never reached GUI construction.
    let blocked = !ipc.exists()
        && !ipc.with_file_name("instance.lock").exists()
        && !read(directory.join("profiler.log")).contains("Connected to 127.0.0.1:")
        && Path::new(&format!("/proc/{pid}")).exists();
    fs::write(directory.join("result.json"), json!({"ready":ready,"trace_complete":read(&trace).trim_end().ends_with("</trace>"),"blocked_before_gui":blocked,"finished_monotonic":clock()}).to_string())?;
    let output = Command::new(systemctl)
        .args([
            "--user",
            "show",
            "lumen-desktop-shell.service",
            "lumen-desktop-ready.service",
            "xdg-desktop-portal.service",
            "-p",
            "Id",
            "-p",
            "ExecMainStartTimestampMonotonic",
            "-p",
            "ActiveEnterTimestampMonotonic",
            "-p",
            "CPUUsageNSec",
        ])
        .output()?;
    fs::write(directory.join("units.txt"), output.stdout)?;
    if blocked {
        unsafe {
            libc::kill(pid as i32, libc::SIGKILL);
        }
    }
    Ok(())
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
        Some("resources") if args.len() == 4 => args[2].parse::<u32>().map_err(io::Error::other)
            .and_then(|pid| resources(pid, Path::new(&args[3]))),
        Some("launch") if args.len() == 5 => launch(&args[2], &args[3], &args[4]),
        Some("collect") if args.len() == 7 => args[2]
            .parse::<u32>()
            .map_err(io::Error::other)
            .and_then(|pid| {
                let result = collect(pid, &args[3], Path::new(&args[4]), &args[5], &args[6]);
                if result.is_err() {
                    // An early collector failure must not strand WaitForClient.
                    if let Some(runtime) = env::var_os("XDG_RUNTIME_DIR") {
                        let run = PathBuf::from(runtime).join(format!("quickshell/by-pid/{pid}"));
                        if !run.join("ipc.sock").exists()
                            && !run.join("instance.lock").exists()
                            && !read(Path::new(&args[4]).join("profiler.log"))
                                .contains("Connected to 127.0.0.1:")
                        {
                            unsafe {
                                libc::kill(pid as i32, libc::SIGKILL);
                            }
                        }
                    }
                }
                result
            }),
        _ => Err(io::Error::other("invalid login profiler arguments")),
    };
    if let Err(error) = result {
        eprintln!("Login profiler: {error}");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_is_once_and_private() {
        let dir = env::temp_dir().join(format!("lumen-profile-test-{}", std::process::id()));
        private_dir(&dir).unwrap();
        assert!(claim(&dir.join("attempted")).unwrap());
        assert!(!claim(&dir.join("attempted")).unwrap());
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            fs::metadata(dir.join("attempted"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn resources_are_bounded_once_private_and_do_not_need_a_qml_profiler() {
        let root = env::temp_dir().join(format!("lumen-resources-test-{}", std::process::id()));
        private_dir(&root).unwrap();
        let ready = root.join("ready");
        fs::write(&ready, "another-boot").unwrap();
        let directory = root.join("capture");
        resources_capture(std::process::id(), &ready, &directory, "fixture-boot", Duration::ZERO).unwrap();
        let result: serde_json::Value = serde_json::from_str(&read(directory.join("result.json"))).unwrap();
        assert_eq!(result["ready"], false);
        assert_eq!(result["samples"], 1);
        let captured = read(directory.join("samples.jsonl"));
        let sample: serde_json::Value = serde_json::from_str(captured.trim()).unwrap();
        assert!(sample["services"].is_object());
        assert!(sample["system_services"].is_object());
        assert!(sample["shell_schedstat"].is_string());
        resources_capture(std::process::id(), &ready, &directory, "fixture-boot", Duration::ZERO).unwrap();
        assert_eq!(read(directory.join("samples.jsonl")), captured);
        for file in ["attempted","metadata.json","samples.jsonl","result.json"] {
            assert_eq!(fs::metadata(directory.join(file)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        fs::write(&ready, "fixture-boot").unwrap();
        resources_capture(std::process::id(), &ready, &root.join("ready-capture"), "fixture-boot", Duration::ZERO).unwrap();
        let result: serde_json::Value = serde_json::from_str(&read(root.join("ready-capture/result.json"))).unwrap();
        assert_eq!(result["ready"], true);
        fs::remove_dir_all(root).unwrap();
    }
}
