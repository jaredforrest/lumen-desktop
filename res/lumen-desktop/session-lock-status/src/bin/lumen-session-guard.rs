//! Single-seat Linux session recovery. Unknown state never authorizes termination.
use serde_json::Value;
use std::{
    env, fs, io,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{
            fs::MetadataExt,
            net::{UnixDatagram, UnixStream},
        },
    },
    path::PathBuf,
    process::{Command, ExitCode, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};
const SHELL: &str = "lumen-desktop-shell.service";
const SECOND: Duration = Duration::from_secs(1);

#[derive(PartialEq, Eq, Debug)]
enum Reply {
    Ok(String),
    Timeout,
    Unknown,
}

fn run(program: &str, args: &[&str]) -> Reply {
    let Ok(result) = Command::new("timeout")
        .args(["-k", "1", "2", program])
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return Reply::Unknown;
    };
    match result.status.code() {
        Some(0) => Reply::Ok(String::from_utf8_lossy(&result.stdout).trim().to_owned()),
        Some(124) => Reply::Timeout,
        _ => Reply::Unknown,
    }
}

struct Owner {
    pid: i32,
    handle: OwnedFd,
    sockets: [(PathBuf, u64, u64); 2],
}
impl Owner {
    fn connect() -> io::Result<Self> {
        let var = |key| {
            env::var_os(key)
                .map(PathBuf::from)
                .ok_or(io::ErrorKind::NotFound)
        };
        let paths = [
            var("SWAYSOCK")?,
            var("XDG_RUNTIME_DIR")?.join(var("WAYLAND_DISPLAY")?),
        ];
        let mut sockets = paths.map(|path| (path, 0, 0));
        let mut owner = None;
        for (path, dev, ino) in &mut sockets {
            let file = fs::symlink_metadata(&*path)?;
            *dev = file.dev();
            *ino = file.ino();
            let socket = UnixStream::connect(&*path)?;
            let mut cred = libc::ucred {
                pid: 0,
                uid: 0,
                gid: 0,
            };
            let mut size = size_of_val(&cred) as libc::socklen_t;
            // SAFETY: the kernel writes at most the provided size into live storage.
            if unsafe {
                libc::getsockopt(
                    socket.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_PEERCRED,
                    (&raw mut cred).cast(),
                    &mut size,
                )
            } != 0
            {
                return Err(io::Error::last_os_error());
            }
            if cred.pid <= 1 || cred.uid != unsafe { libc::geteuid() } || file.uid() != cred.uid {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            if let Some((pid, _)) = &owner {
                if *pid != cred.pid {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
            } else {
                let mut fd = -1i32;
                let mut len = size_of_val(&fd) as libc::socklen_t;
                // SAFETY: Linux SO_PEERPIDFD returns a newly owned descriptor, immune to PID reuse.
                if unsafe {
                    libc::getsockopt(
                        socket.as_raw_fd(),
                        libc::SOL_SOCKET,
                        77,
                        (&raw mut fd).cast(),
                        &mut len,
                    )
                } != 0
                {
                    return Err(io::Error::last_os_error());
                }
                owner = Some((cred.pid, unsafe { OwnedFd::from_raw_fd(fd) }));
            }
        }
        let (pid, handle) = owner.unwrap();
        if fs::read_to_string(format!("/proc/{pid}/comm"))?.trim() != "sway" {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            pid,
            handle,
            sockets,
        })
    }
    fn signal(&self, n: i32) -> bool {
        // SAFETY: no pointer arguments are dereferenced for a null siginfo.
        unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.handle.as_raw_fd(),
                n,
                std::ptr::null::<libc::siginfo_t>(),
                0u32,
            ) == 0
        }
    }
    fn current(&self) -> bool {
        self.signal(0)
            && self.sockets.iter().all(|(path, d, i)| {
                fs::symlink_metadata(path).is_ok_and(|m| m.dev() == *d && m.ino() == *i)
            })
    }
}

fn lock_state(reply: &Reply) -> Option<bool> {
    let Reply::Ok(text) = reply else { return None };
    let data: Value = serde_json::from_str(text).ok()?;
    let lock = &data["lumen_session_lock"];
    if lock["version"] != 1 || lock["available"] != true || !lock["revision"].is_u64() {
        return None;
    }
    lock["locked"].as_bool()
}
fn version() -> Reply {
    run("swaymsg", &["-r", "-t", "get_version"])
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Fault {
    Display,
    Exhausted,
    Shell(u32),
}
#[derive(Default)]
struct History {
    issue: Option<(Fault, Instant, u32)>,
    healthy: Option<Instant>,
}
impl History {
    fn observe(&mut self, issue: Option<Fault>, now: Instant) -> Option<Fault> {
        let Some(issue) = issue else {
            // One healthy sample interrupts the consecutive misses. Keep the
            // outage clock until the UI has remained healthy for five seconds.
            if let Some((_, _, count)) = self.issue.as_mut() {
                *count = 0;
            }
            if now.duration_since(*self.healthy.get_or_insert(now)) >= 5 * SECOND {
                self.issue = None
            }
            return None;
        };
        self.healthy = None;
        let (last, start, count) = self.issue.get_or_insert((issue, now, 0));
        if *last != issue {
            (*last, *start, *count) = (issue, now, 0)
        }
        *count += 1;
        let delay = if matches!(issue, Fault::Shell(_)) {
            6
        } else {
            30
        };
        (*count >= 3 && now.duration_since(*start) >= delay * SECOND).then_some(issue)
    }
}

fn shell_status() -> Option<String> {
    match run(
        "systemctl",
        &["--user", "show", "-p", "ActiveState,MainPID,Result", SHELL],
    ) {
        Reply::Ok(s) => Some(s),
        _ => None,
    }
}
fn field<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    s.lines().find_map(|l| l.strip_prefix(key))
}
fn classify() -> Result<Option<Fault>, ()> {
    let state = version();
    if state == Reply::Timeout && run("wayland-info", &[]) == Reply::Timeout {
        return Ok(Some(Fault::Display));
    }
    if lock_state(&state).ok_or(())? {
        // A locked session may intentionally stop rendering the desktop.
        return Err(());
    }
    let status = shell_status().ok_or(())?;
    match field(&status, "ActiveState=") {
        Some("failed") if field(&status, "Result=") == Some("start-limit-hit") => {
            Ok(Some(Fault::Exhausted))
        }
        Some("active") => {
            let pid = field(&status, "MainPID=").ok_or(())?;
            let id = pid.parse::<u32>().ok().filter(|v| *v > 1).ok_or(())?;
            match run(
                "quickshell",
                &["ipc", "--pid", pid, "call", "desktop", "status"],
            ) {
                Reply::Timeout => Ok(Some(Fault::Shell(id))),
                Reply::Ok(s)
                    if serde_json::from_str::<Value>(&s).is_ok_and(|v| v["screens"].is_array()) =>
                {
                    Ok(None)
                }
                _ => Err(()),
            }
        }
        _ => Err(()),
    }
}

fn monitor(terminate: bool) -> io::Result<()> {
    let owner = Owner::connect()?;
    let notify = UnixDatagram::unbound()?;
    notify.connect(env::var_os("NOTIFY_SOCKET").ok_or(io::ErrorKind::NotFound)?)?;
    let mut history = History::default();
    let mut last = Instant::now();
    while owner.current() {
        notify.send(b"WATCHDOG=1")?;
        let result = classify();
        let now = Instant::now();
        if now.duration_since(last) > 10 * SECOND || result.is_err() {
            history = History::default()
        }
        last = now;
        if let Ok(observation) = result {
            if let Some(fault) = history.observe(observation, now) {
                if !owner.current() {
                    break;
                }
                match fault {
                    Fault::Shell(pid) => {
                        if shell_status().is_some_and(|s| {
                            field(&s, "MainPID=") == Some(pid.to_string().as_str())
                                && field(&s, "ActiveState=") == Some("active")
                        }) && owner.current()
                        {
                            eprintln!("Restarting unresponsive Lumen shell");
                            run("systemctl", &["--user", "--no-block", "try-restart", SHELL]);
                        }
                    }
                    _ if terminate && classify() == Ok(Some(fault)) && owner.current() => {
                        eprintln!("Ending graphical login after sustained {fault:?} failure");
                        if owner.signal(libc::SIGTERM) {
                            sleep(4 * SECOND);
                            if owner.current() {
                                owner.signal(libc::SIGKILL);
                            }
                        }
                        return Ok(());
                    }
                    _ => eprintln!("Sustained {fault:?} failure, automatic logout disabled"),
                }
                history = History::default();
            }
        }
        sleep(2 * SECOND)
    }
    Ok(())
}

// Invoked as the desktop user before sleep.target, while the user manager is still available.
fn prepare() -> bool {
    let uid = unsafe { libc::geteuid() }.to_string();
    let Ok(list) = Command::new("pgrep")
        .args(["-x", "-u", &uid, "sway"])
        .output()
    else {
        return false;
    };
    if list.status.code() == Some(1) {
        return true;
    }
    let Ok(pid) = String::from_utf8(list.stdout) else {
        return false;
    };
    let pid = pid.trim();
    if !list.status.success() || pid.parse::<u32>().is_err() {
        return false;
    }
    let Ok(exe) = env::current_exe() else {
        return false;
    };
    Command::new("systemd-run")
        .env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"))
        .args(["--user", "--quiet", "--wait", "--collect", "--pipe"])
        .arg("--setenv=PATH")
        .arg(exe)
        .args(["cover", pid])
        .status()
        .is_ok_and(|s| s.success())
}
fn cover(expected: &str) -> bool {
    let Ok(owner) = Owner::connect() else {
        return false;
    };
    if owner.pid.to_string() != expected || !owner.current() {
        return false;
    }
    if lock_state(&version()) == Some(true) {
        return owner.current();
    }
    if !matches!(
        run(
            "systemd-run",
            &[
                "--user",
                "--collect",
                "--property=ExitType=cgroup",
                "lumen-lock"
            ]
        ),
        Reply::Ok(_)
    ) {
        return false;
    }
    let start = Instant::now();
    while start.elapsed() < 5 * SECOND {
        if lock_state(&version()) == Some(true) {
            return owner.current();
        }
        sleep(Duration::from_millis(100))
    }
    false
}
fn main() -> ExitCode {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let success = match args.first().map(String::as_str) {
        Some("prepare") => prepare(),
        Some("cover") => args.get(1).is_some_and(|pid| cover(pid)),
        Some("monitor" | "recover") => monitor(args[0] == "recover")
            .map_err(|e| eprintln!("Session supervision unavailable: {e}"))
            .is_ok(),
        _ => false,
    };
    if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_lock_evidence_is_never_a_release() {
        for response in [Reply::Timeout, Reply::Unknown,Reply::Ok("{}".into()),Reply::Ok(r#"{"lumen_session_lock":{"available":false,"revision":2,"locked":false,"version":1}}"#.into())]{
            assert_eq!(lock_state(&response),None)
        }
        for locked in [false, true] {
            let json = serde_json::json!({"lumen_session_lock":{"version":1,"available":true,"revision":9,"locked":locked}});
            assert_eq!(lock_state(&Reply::Ok(json.to_string())), Some(locked));
        }
    }
    #[test]
    fn elapsed_time_alone_is_insufficient() {
        let start = Instant::now();
        for issue in [Fault::Display, Fault::Exhausted] {
            let mut h = History::default();
            assert_eq!(h.observe(Some(issue), start), None);
            assert_eq!(h.observe(Some(issue), start + 30 * SECOND), None);
            assert_eq!(h.observe(Some(issue), start + 31 * SECOND), Some(issue));
        }
    }
    #[test]
    fn changing_failure_and_pid_restart_the_clock() {
        let mut h = History::default();
        let t = Instant::now();
        for (seconds, issue) in [
            (0, Fault::Display),
            (6, Fault::Display),
            (12, Fault::Exhausted),
            (20, Fault::Shell(5)),
            (25, Fault::Shell(5)),
            (26, Fault::Shell(6)),
            (30, Fault::Shell(6)),
        ] {
            assert_eq!(h.observe(Some(issue), t + seconds * SECOND), None);
        }
        assert_eq!(
            h.observe(Some(Fault::Shell(6)), t + 32 * SECOND),
            Some(Fault::Shell(6))
        );
    }
    #[test]
    fn brief_response_interrupts_escalation_and_stable_recovery_clears_history() {
        let mut h = History::default();
        let t = Instant::now();
        let failed = Some(Fault::Display);
        for seconds in [0, 6, 12, 18, 24] {
            assert_eq!(h.observe(failed, t + seconds * SECOND), None);
        }
        h.observe(None, t + 26 * SECOND);
        assert_eq!(h.observe(failed, t + 32 * SECOND), None);
        assert_eq!(h.observe(failed, t + 38 * SECOND), None);
        assert_eq!(h.observe(failed, t + 44 * SECOND), failed);
        for seconds in [46, 48, 50, 52] {
            h.observe(None, t + seconds * SECOND);
        }
        assert!(h.issue.is_none());
    }
}
