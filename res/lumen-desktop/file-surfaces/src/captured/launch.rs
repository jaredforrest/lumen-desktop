use super::{Path, Unavailable};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
pub(super) fn uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut result = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            result.push(*byte as char);
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}

pub(super) fn run_open(command: &str, args: &[&str]) -> Result<(), Unavailable> {
    let mut launcher = if std::env::var("LUMEN_LAUNCH_SCOPES").as_deref() == Ok("1") {
        let mut scoped = Command::new("lumen-launch-app");
        scoped.arg("--").arg(command).args(args);
        scoped
    } else {
        let mut direct = Command::new(command);
        direct.args(args);
        direct
    };
    let mut child = launcher
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| {
            Unavailable::new(
                "provider_failure",
                "The application launcher is unavailable",
            )
        })?;
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) | Err(_) => {
                return Err(Unavailable::new(
                    "dispatch_failed",
                    "The application launcher reported a failure",
                ));
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Unavailable::new(
                    "dispatch_unknown",
                    "The launcher did not acknowledge Open; check whether the application opened before trying again",
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
        }
    }
}
