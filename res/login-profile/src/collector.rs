use super::{
    Command, Duration, Instant, OpenOptions, OpenOptionsExt, Path, PathBuf,
    Stdio, Write, clock, env, fs, io, json, read, sample, thread,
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

fn wait_for_desktop(
    pid: u32,
    systemctl: &str,
    child: &mut Profiler,
    samples: &mut fs::File,
    start: Instant,
) -> io::Result<bool> {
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
    Ok(ready)
}

fn finish(child: &mut Profiler, trace: &Path) -> io::Result<()> {
    if let Some(input) = child.stdin.as_mut() {
        let _ = input.write_all(b"flush\n");
    }
    let flush_start = Instant::now();
    while flush_start.elapsed() < Duration::from_secs(8) {
        if read(trace).trim_end().ends_with("</trace>") || child.try_wait()?.is_some() {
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
    Ok(())
}

fn save_units(systemctl: &str, directory: &Path) -> io::Result<()> {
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
    Ok(())
}

fn create_log(path: PathBuf) -> io::Result<fs::File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

fn collect(
    pid: u32,
    port: &str,
    directory: &Path,
    profiler: &str,
    systemctl: &str,
) -> io::Result<()> {
    let log = create_log(directory.join("profiler.log"))?;
    let mut samples = create_log(directory.join("samples.jsonl"))?;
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
    let ready = wait_for_desktop(pid, systemctl, &mut child, &mut samples, start)?;
    finish(&mut child, &trace)?;
    // Upstream creates IPC only after WaitForClient returns. Stop the sole
    // profiler first; restart only a shell that never reached GUI construction.
    let blocked = !ipc.exists()
        && !ipc.with_file_name("instance.lock").exists()
        && !read(directory.join("profiler.log")).contains("Connected to 127.0.0.1:")
        && Path::new(&format!("/proc/{pid}")).exists();
    fs::write(
        directory.join("result.json"),
        json!({"ready":ready,"trace_complete":read(&trace).trim_end().ends_with("</trace>"),
                "blocked_before_gui":blocked,"finished_monotonic":clock()})
        .to_string(),
    )?;
    save_units(systemctl, directory)?;
    if blocked {
        unsafe {
            libc::kill(pid as i32, libc::SIGKILL);
        }
    }
    Ok(())
}

pub(super) fn run(pid: u32, args: &[String]) -> io::Result<()> {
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
}
