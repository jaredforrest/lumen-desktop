use super::{AsRawFd, Command, DEADLINE, MAX_BYTES, Read, Stdio, Value};
fn boottime() -> Result<f64, String> {
    let mut stamp = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: The output stamp is aligned and writable for the synchronous boottime query.
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut stamp) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(stamp.tv_sec as f64 + stamp.tv_nsec as f64 / 1_000_000_000.0)
}

pub(super) fn read_graph() -> Result<Value, String> {
    let end = boottime()? + DEADLINE;
    let binary = std::env::var_os("LUMEN_PW_DUMP").unwrap_or_else(|| "pw-dump".into());
    let mut child = Command::new(binary)
        .arg("--no-colors")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    let result = collect(&mut child, end);
    if child.try_wait().ok().flatten().is_none() {
        let _ = child.kill();
    }
    let _ = child.wait();
    result
}

fn collect(child: &mut std::process::Child, end: f64) -> Result<Value, String> {
    let mut output = child.stdout.take().ok_or("PipeWire graph is unavailable")?;
    let descriptor = output.as_raw_fd();
    // SAFETY: The child output owns descriptor throughout collection. F_GETFL takes no argument.
    let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFL) };
    // SAFETY: F_SETFL accepts the integer flags read from this same output pipe.
    if flags < 0 || unsafe { libc::fcntl(descriptor, libc::F_SETFL, flags | libc::O_NONBLOCK) } != 0
    {
        return Err(std::io::Error::last_os_error().to_string());
    }

    let bytes = read_all(&mut output, descriptor, end)?;
    wait(child, end)?;
    if boottime()? >= end {
        return Err("Capture observation timed out".into());
    }
    let value = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if boottime()? >= end {
        return Err("Capture observation timed out".into());
    }
    Ok(value)
}
fn wait(child: &mut std::process::Child, end: f64) -> Result<(), String> {
    while child
        .try_wait()
        .map_err(|error| error.to_string())?
        .is_none()
    {
        if boottime()? >= end {
            return Err("Capture observation timed out".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    if !child.wait().map_err(|error| error.to_string())?.success() {
        return Err("PipeWire graph is unavailable".into());
    }
    Ok(())
}
fn read_all(output: &mut impl Read, descriptor: i32, end: f64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    loop {
        if !ready(descriptor, end)? {
            continue;
        }
        let mut chunk = [0_u8; 65_536];
        let capacity = chunk.len().min(MAX_BYTES - bytes.len() + 1);
        match output.read(&mut chunk[..capacity]) {
            Ok(0) => break,
            Ok(count) => {
                bytes.extend_from_slice(&chunk[..count]);
                if bytes.len() > MAX_BYTES {
                    return Err("Capture graph exceeds supported byte limit".into());
                }
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::Interrupted =>
            {
                continue;
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(bytes)
}
fn ready(descriptor: i32, end: f64) -> Result<bool, String> {
    let remaining = end - boottime()?;
    if remaining <= 0.0 {
        return Err("Capture observation timed out".into());
    }
    let mut poll = libc::pollfd {
        fd: descriptor,
        events: libc::POLLIN,
        revents: 0,
    };
    let timeout = (remaining * 1000.0).ceil().clamp(1.0, i32::MAX as f64) as i32;
    // SAFETY: The poll count matches the single writable pollfd on the stack.
    let ready = unsafe { libc::poll(&mut poll, 1, timeout) };
    if ready < 0 {
        if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            return Ok(false);
        }
        return Err(std::io::Error::last_os_error().to_string());
    }
    if boottime()? >= end {
        return Err("Capture observation timed out".into());
    }
    if ready == 0 {
        return Err("Capture observation timed out".into());
    }
    Ok(true)
}
