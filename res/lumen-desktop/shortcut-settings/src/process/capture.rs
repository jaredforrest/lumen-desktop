use super::{AsRawFd, Child, Duration, INTERRUPTED, Instant, Ordering, Read, Reply, Result};

pub(super) fn collect(
    child: &mut Child,
    pid: i32,
    budget: Duration,
    stderr: &mut Vec<u8>,
) -> Result<Reply> {
    let mut output = child.stdout.take().ok_or("Missing provider output")?;
    let mut errors = child.stderr.take().ok_or("Missing provider diagnostics")?;
    nonblocking([output.as_raw_fd(), errors.as_raw_fd()])?;
    let deadline = Instant::now() + budget;
    let mut stdout = Vec::new();
    let mut open = [true, true];
    loop {
        check_budget(deadline)?;
        let mut polls = [
            libc::pollfd {
                fd: if open[0] { output.as_raw_fd() } else { -1 },
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: if open[1] { errors.as_raw_fd() } else { -1 },
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        // SAFETY: The array holds two writable pollfds for the captured output pipes.
        unsafe {
            libc::poll(polls.as_mut_ptr(), 2, 10);
        }

        if polls[0].revents != 0 {
            read(&mut output, &mut open[0], &mut stdout, 524288)?;
        }
        if polls[1].revents != 0 {
            read(&mut errors, &mut open[1], stderr, 65536)?;
        }
        if !open[0]
            && !open[1]
            && let Some(success) = completion(pid)?
        {
            return Ok(Reply { stdout, success });
        }
    }
}
fn read(pipe: &mut impl Read, open: &mut bool, target: &mut Vec<u8>, limit: usize) -> Result<()> {
    let mut buffer = [0u8; 4096];
    match pipe.read(&mut buffer) {
        Ok(0) => *open = false,
        Ok(n) => {
            if target.len() + n > limit {
                return Err(
                    "Settings provider exceeded its output limit; outcome is unconfirmed".into(),
                );
            }
            target.extend_from_slice(&buffer[..n]);
        }
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        Err(_) => {
            return Err("Settings provider output failed; outcome is unconfirmed".into());
        }
    }

    Ok(())
}
fn completion(pid: i32) -> Result<Option<bool>> {
    // SAFETY: Linux siginfo_t uses zeroable scalar storage, including the no-event pid.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    // SAFETY: waitid writes one siginfo_t and WNOWAIT leaves the provider unreaped.
    if unsafe {
        libc::waitid(
            libc::P_PID,
            pid as u32,
            &mut info,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        )
    } < 0
    {
        return Err("Could not observe settings provider completion".into());
    }
    // SAFETY: WEXITED selects child status data, with zero pid when WNOHANG finds no event.
    if unsafe { info.si_pid() } != 0 {
        return Ok(Some(
            // SAFETY: CLD_EXITED with a nonzero child pid selects the initialized exit-status field.
            info.si_code == libc::CLD_EXITED && unsafe { info.si_status() } == 0,
        ));
    }
    Ok(None)
}

fn nonblocking(fds: [i32; 2]) -> Result<()> {
    for fd in fds {
        // SAFETY: F_GETFL needs no third argument for the borrowed pipe.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        // SAFETY: F_SETFL takes the original integer flags with nonblocking mode added.
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err("Could not bound provider pipes".into());
        }
    }
    Ok(())
}

fn check_budget(deadline: Instant) -> Result<()> {
    if INTERRUPTED.load(Ordering::SeqCst) {
        return Err("Settings operation interrupted; outcome is unconfirmed".into());
    }
    if Instant::now() >= deadline {
        return Err("Settings provider timed out; outcome is unconfirmed".into());
    }
    Ok(())
}
