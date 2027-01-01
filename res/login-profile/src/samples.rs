use super::{Path, clock, fs, json, read};

pub(super) fn threads(pid: u32) -> serde_json::Value {
    let mut rows = serde_json::Map::new();
    let mut truncated = false;
    if let Ok(entries) = fs::read_dir(format!("/proc/{pid}/task")) {
        for (index, entry) in entries.flatten().enumerate() {
            if index == 64 {
                truncated = true;
                break;
            }
            rows.insert(
                entry.file_name().to_string_lossy().into_owned(),
                json!({
                    "stat":read(entry.path().join("stat")),
                    "schedstat":read(entry.path().join("schedstat")),
                }),
            );
        }
    }
    json!({"rows":rows,"truncated":truncated})
}
fn child_counters(path: &Path, services: &mut serde_json::Map<String, serde_json::Value>) {
    if let Ok(children) = fs::read_dir(path) {
        for child in children.flatten() {
            let cpu = read(child.path().join("cpu.stat"));
            if !cpu.is_empty() {
                services.insert(child.file_name().to_string_lossy().into_owned(), json!(cpu));
            }
        }
    }
}

pub(super) fn sample(pid: u32, profiler_pid: u32) -> serde_json::Value {
    let mut services = serde_json::Map::new();
    // Read counters directly: spawning systemctl repeatedly distorts the workload.
    // SAFETY: getuid takes no arguments. Use one real UID for every cgroup in this sample.
    let uid = unsafe { libc::getuid() };
    if let Ok(entries) = fs::read_dir(format!(
        "/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service"
    )) {
        for entry in entries.flatten() {
            child_counters(&entry.path(), &mut services);
        }
    }
    let mut system_services = serde_json::Map::new();
    if let Ok(entries) = fs::read_dir("/sys/fs/cgroup/system.slice") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".service") {
                let cpu = read(entry.path().join("cpu.stat"));
                if !cpu.is_empty() {
                    system_services.insert(name, json!(cpu));
                }
            }
        }
    }
    let mut processes = serde_json::Map::new();
    for unit in [
        "lumen-desktop-shell.service",
        "wireplumber.service",
        "airpods-companion.service",
    ] {
        let group = format!(
            "/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/app.slice/{unit}"
        );
        for pid in read(Path::new(&group).join("cgroup.procs"))
            .split_whitespace()
            .filter_map(|v| v.parse::<u32>().ok())
        {
            processes.insert(
                format!("{unit}/{pid}"),
                json!({
                    "stat":read(format!("/proc/{pid}/stat")),
                    "schedstat":read(format!("/proc/{pid}/schedstat")),
                    "io":read(format!("/proc/{pid}/io")),
                    "threads":threads(pid),
                }),
            );
        }
    }
    json!({"monotonic":clock(), "shell_stat":read(format!("/proc/{pid}/stat")),
            "shell_schedstat":read(format!("/proc/{pid}/schedstat")),
            "profiler_stat":read(format!("/proc/{profiler_pid}/stat")), "services":services,
            "system_services":system_services, "processes":processes, "cpu_pressure":read("/proc/pressure/cpu"),
            "io_pressure":read("/proc/pressure/io"), "energy_preference":
                read("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference")})
}
