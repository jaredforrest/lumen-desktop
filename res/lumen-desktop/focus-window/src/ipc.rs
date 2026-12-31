use super::{Command, Duration, Instant, Read, Result, Stdio, Value, thread};
pub(super) fn swaymsg(args: &[&str]) -> Result<Value> {
    let mut child = Command::new("swaymsg")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("Sway output unavailable")?;
    let stderr = child.stderr.take().ok_or("Sway error output unavailable")?;
    let output = thread::spawn(move || collect_pipe(stdout, 16 * 1024 * 1024));
    let errors = thread::spawn(move || collect_pipe(stderr, 65536));
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = output.join().map_err(|_| "Sway output reader failed")??;
                let _ = errors.join();
                if !status.success() {
                    return Err("swaymsg rejected the request".into());
                }
                return serde_json::from_slice(&output).map_err(|e| e.to_string());
            }
            Ok(None) if started.elapsed() < Duration::from_secs(4) => {
                thread::sleep(Duration::from_millis(10))
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("swaymsg timed out".into());
            }
            Err(error) => return Err(error.to_string()),
        }
    }
}
fn collect_pipe(mut pipe: impl Read, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut oversized = false;
    loop {
        let count = pipe.read(&mut chunk).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        if bytes.len() + count > limit {
            oversized = true;
        }
        if !oversized {
            bytes.extend_from_slice(&chunk[..count]);
        }
    }
    if oversized {
        Err("Sway response is too large".into())
    } else {
        Ok(bytes)
    }
}
