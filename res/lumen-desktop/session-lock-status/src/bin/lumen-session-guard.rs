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

#[path = "guard/monitor.rs"]
mod monitor;
#[path = "guard/owner.rs"]
mod owner;
use monitor::monitor;
use owner::Owner;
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

// Invoked as the desktop user before sleep.target, while the user manager is still available.
fn prepare() -> bool {
    // SAFETY: geteuid returns a scalar session UID and takes no pointers.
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
