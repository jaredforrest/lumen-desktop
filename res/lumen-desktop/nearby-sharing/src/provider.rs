use super::{
    AsRawFd, Command, CommandExt, Duration, Instant, LIMIT, Path, Stdio, Value, io, normalize,
};
pub(super) fn status(provider: &Path, timeout: Duration) -> Result<Value, String> {
    let deadline = Instant::now() + timeout;
    let mut command = Command::new(provider);
    command
        .arg("status")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // SAFETY: The post-fork hook only calls setsid and captures errno without allocation or locks.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    let mut child = command.spawn().map_err(|_| "Provider status failed")?;
    let pid = child.id() as i32;
    let result = read_status(&child, pid, deadline);
    // The leader remains unreaped until the complete owned process group is retired.
    // SAFETY: setsid created this group and WNOWAIT reserves its leader PID through this signal.
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
    let _ = child.wait();
    result
}

fn read_status(child: &std::process::Child, pid: i32, deadline: Instant) -> Result<Value, String> {
    let (output, diagnostic) = read_output(child, deadline)?;
    wait_for_exit(pid, deadline)?;
    if diagnostic {
        return Err("Provider emitted a diagnostic".into());
    }
    let value = serde_json::from_slice(&output).map_err(|_| "Invalid provider status")?;
    let value = normalize(value)?;
    if Instant::now() > deadline {
        return Err("Provider status deadline".into());
    }
    Ok(value)
}
fn wait_for_exit(pid: i32, deadline: Instant) -> Result<(), String> {
    // SAFETY: Linux siginfo_t admits zeroed storage, including the no-event PID sentinel.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    loop {
        if Instant::now() >= deadline {
            return Err("Provider status deadline".into());
        }
        // SAFETY: info is writable and aligned for waitid, and WNOWAIT leaves reaping to Child.
        let rc = unsafe {
            libc::waitid(
                libc::P_PID,
                pid as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        if rc != 0 {
            return Err("Provider status failed".into());
        }
        // SAFETY: Successful child wait writes the child PID or leaves the zero no-event sentinel.
        if unsafe { info.si_pid() } != 0 {
            break;
        }
        std::thread::sleep(
            Duration::from_millis(5).min(deadline.saturating_duration_since(Instant::now())),
        );
    }
    // SAFETY: The nonzero PID and CLD_EXITED guard select the child exit status field.
    if info.si_code != libc::CLD_EXITED || unsafe { info.si_status() } != 0 {
        return Err("Provider status failed".into());
    }
    Ok(())
}
fn read_output(child: &std::process::Child, deadline: Instant) -> Result<(Vec<u8>, bool), String> {
    let mut fds = output_fds(child)?;
    let mut output = Vec::new();
    let mut total = 0;
    let mut diagnostic = false;
    while fds.iter().any(|f| f.fd >= 0) {
        if !poll(&mut fds, deadline)? {
            continue;
        }
        for (index, fd) in fds.iter_mut().enumerate() {
            if fd.fd < 0 || fd.revents == 0 {
                continue;
            }
            let mut buffer = [0u8; 4096];
            // SAFETY: The child owns this pipe and the requested length is capped at the writable buffer size.
            let count = unsafe {
                libc::read(
                    fd.fd,
                    buffer.as_mut_ptr().cast(),
                    buffer.len().min(LIMIT + 1 - total),
                )
            };
            if count < 0 {
                return Err("Provider status failed".into());
            }
            if count == 0 {
                fd.fd = -1;
                continue;
            }
            total += count as usize;
            if total > LIMIT {
                return Err("Provider status exceeds byte budget".into());
            }
            if index == 0 {
                output.extend_from_slice(&buffer[..count as usize]);
            } else {
                diagnostic = true;
            }
        }
    }
    Ok((output, diagnostic))
}
fn poll(fds: &mut [libc::pollfd], deadline: Instant) -> Result<bool, String> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err("Provider status deadline".into());
    }
    let millis = remaining.as_millis().clamp(1, i32::MAX as u128) as i32;
    // SAFETY: poll has exclusive access to exactly the supplied number of contiguous pollfd entries.
    let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, millis) };
    if ready == 0 {
        return Err("Provider status deadline".into());
    }
    if ready < 0 {
        if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            return Ok(false);
        }
        return Err("Provider status failed".into());
    }
    Ok(true)
}
fn output_fds(child: &std::process::Child) -> Result<[libc::pollfd; 2], String> {
    let stdout = child
        .stdout
        .as_ref()
        .ok_or("Provider status failed")?
        .as_raw_fd();
    let stderr = child
        .stderr
        .as_ref()
        .ok_or("Provider status failed")?
        .as_raw_fd();
    let fds = [
        libc::pollfd {
            fd: stdout,
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: stderr,
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    Ok(fds)
}
