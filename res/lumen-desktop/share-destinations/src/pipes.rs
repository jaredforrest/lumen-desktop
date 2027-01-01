use super::{AsRawFd, Duration, INTERRUPTED, Instant, LIMIT, Ordering, Read, Result, Write};

use std::process::{Child, ChildStdin};
pub(super) fn pump(
    child: &mut Child,
    pid: i32,
    request: Option<&[u8]>,
    timeout: Duration,
) -> Result<Vec<u8>> {
    let input = child.stdin.take().ok_or("Missing input")?;
    let mut output = child.stdout.take().ok_or("Missing output")?;
    let mut diagnostic = child.stderr.take().ok_or("Missing diagnostic")?;
    nonblocking([
        input.as_raw_fd(),
        output.as_raw_fd(),
        diagnostic.as_raw_fd(),
    ])?;
    let bytes = request.unwrap_or(&[]);
    let mut written = 0;
    let mut input = (!bytes.is_empty()).then_some(input);
    let deadline = Instant::now() + timeout;
    let mut out = vec![];
    let mut out_open = true;
    let mut err_open = true;
    while input.is_some() || out_open || err_open {
        if INTERRUPTED.load(Ordering::SeqCst) {
            return Err("Sharing interrupted; provider outcome is unconfirmed".into());
        }
        if Instant::now() >= deadline {
            return Err("Share provider did not respond in time".into());
        }

        let fds = poll(
            &input,
            out_open.then(|| output.as_raw_fd()),
            err_open.then(|| diagnostic.as_raw_fd()),
        );
        if fds[0].revents != 0 {
            write_input(&mut input, bytes, &mut written)?;
        }
        if fds[1].revents != 0 {
            read_stream(&mut output, false, &mut out_open, &mut out)?;
        }
        if fds[2].revents != 0 {
            read_stream(&mut diagnostic, true, &mut err_open, &mut out)?;
        }
    }
    completion(pid, deadline, out)
}
fn poll(
    input: &Option<ChildStdin>,
    output: Option<i32>,
    diagnostic: Option<i32>,
) -> [libc::pollfd; 3] {
    let mut fds = [
        libc::pollfd {
            fd: input.as_ref().map_or(-1, AsRawFd::as_raw_fd),
            events: libc::POLLOUT,
            revents: 0,
        },
        libc::pollfd {
            fd: output.unwrap_or(-1),
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: diagnostic.unwrap_or(-1),
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    // SAFETY: All three pollfd entries are exclusively writable. Negative descriptors disable inactive slots.
    unsafe {
        libc::poll(fds.as_mut_ptr(), 3, 10);
    }

    fds
}
fn write_input(input: &mut Option<ChildStdin>, bytes: &[u8], written: &mut usize) -> Result<()> {
    let stream = input.as_mut().ok_or("Share provider input closed")?;
    match stream.write(&bytes[*written..]) {
        Ok(0) => return Err("Share provider refused request".into()),
        Ok(n) => {
            *written += n;
            if *written == bytes.len() {
                input.take();
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        Err(_) => return Err("Share provider refused request".into()),
    }

    Ok(())
}
fn read_stream(
    stream: &mut dyn Read,
    diagnostic: bool,
    open: &mut bool,
    out: &mut Vec<u8>,
) -> Result<()> {
    let mut buf = [0; 4096];
    match stream.read(&mut buf) {
        Ok(0) => *open = false,
        Ok(n) => {
            if diagnostic {
                return Err("Provider reported a diagnostic; open its application".into());
            }
            out.extend_from_slice(&buf[..n]);
            if out.len() > LIMIT {
                return Err("Provider response exceeds size limit".into());
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        Err(_) => return Err("Cannot read provider response".into()),
    }

    Ok(())
}
fn completion(pid: i32, deadline: Instant, out: Vec<u8>) -> Result<Vec<u8>> {
    loop {
        if INTERRUPTED.load(Ordering::SeqCst) {
            return Err("Sharing interrupted; provider outcome is unconfirmed".into());
        }
        if Instant::now() >= deadline {
            return Err("Provider did not finish in time".into());
        }
        // SAFETY: Zero is a valid Linux siginfo_t representation with no reported child PID.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        // SAFETY: waitid writes to a live siginfo_t and leaves the session leader unreaped for cleanup.
        let r = unsafe {
            libc::waitid(
                libc::P_PID,
                pid as u32,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        if r < 0 {
            return Err("Cannot observe provider completion".into());
        }
        // SAFETY: Successful waitid for a child supplies its PID or zero when no event is ready.
        if unsafe { info.si_pid() } != 0 {
            // SAFETY: Short-circuiting limits the exit status read to a normal child exit.
            if info.si_code != libc::CLD_EXITED || unsafe { info.si_status() } != 0 {
                return Err("Provider failed; open its application".into());
            }
            return Ok(out);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn nonblocking(fds: [i32; 3]) -> Result<()> {
    for fd in fds {
        // SAFETY: These are owned child pipe descriptors. F_SETFL expects integer status flags.
        if unsafe { libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
            return Err("Cannot bound provider pipes".into());
        }
    }
    Ok(())
}
