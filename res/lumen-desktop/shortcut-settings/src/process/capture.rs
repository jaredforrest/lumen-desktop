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
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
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
    if unsafe { info.si_pid() } != 0 {
        return Ok(Some(
            info.si_code == libc::CLD_EXITED && unsafe { info.si_status() } == 0,
        ));
    }
    Ok(None)
}

fn nonblocking(fds: [i32; 2]) -> Result<()> {
    for fd in fds {
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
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
