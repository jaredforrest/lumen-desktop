use super::{Command, CommandExt, Duration, Instant, LIMIT, Path, Result, Stdio, pipes};
// Hold the session leader unreaped until the entire owned group is retired.
// Subreaper ownership is scoped to this synchronous single-operation executable.
pub(super) fn exchange(
    command: &Path,
    action: &str,
    request: Option<&[u8]>,
    timeout: Duration,
) -> Result<Vec<u8>> {
    if request.is_some_and(|x| x.len() > LIMIT) {
        return Err("Share request exceeds size limit".into());
    }

    let (mut child, previous) = spawn(command, action)?;
    let pid = child.id() as i32;
    let result = pipes::pump(&mut child, pid, request, timeout);
    cleanup(&mut child, pid, previous)?;
    result
}
fn spawn(command: &Path, action: &str) -> Result<(std::process::Child, libc::c_int)> {
    let mut previous: libc::c_int = 0;
    if unsafe { libc::prctl(libc::PR_GET_CHILD_SUBREAPER, &mut previous, 0, 0, 0) } != 0
        || unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } != 0
    {
        return Err("Cannot own provider descendants".into());
    }
    let mut cmd = Command::new(command);
    cmd.arg(action)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    let spawned = cmd.spawn();
    let child = match spawned {
        Ok(c) => c,
        Err(_) => {
            unsafe {
                libc::prctl(libc::PR_SET_CHILD_SUBREAPER, previous, 0, 0, 0);
            }
            return Err("Share provider could not start".into());
        }
    };

    Ok((child, previous))
}
fn cleanup(child: &mut std::process::Child, pid: i32, previous: libc::c_int) -> Result<()> {
    let mut block: libc::sigset_t = unsafe { std::mem::zeroed() };
    let mut mask = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut block);
        libc::sigaddset(&mut block, libc::SIGTERM);
        libc::sigaddset(&mut block, libc::SIGINT);
        libc::pthread_sigmask(libc::SIG_BLOCK, &block, &mut mask);
        libc::kill(-pid, libc::SIGKILL);
    }
    let leader = child.wait();
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut result = leader
        .map(|_| ())
        .map_err(|_| "Could not reap provider".to_string());
    loop {
        let r = unsafe { libc::waitpid(-pid, std::ptr::null_mut(), libc::WNOHANG) };
        if r < 0 {
            if std::io::Error::last_os_error().raw_os_error() != Some(libc::ECHILD) {
                result = Err("Could not reap provider descendants".into())
            }
            break;
        }
        if r == 0 {
            if Instant::now() >= deadline {
                result = Err("Provider descendants did not finish cleanup".into());
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    unsafe {
        libc::prctl(libc::PR_SET_CHILD_SUBREAPER, previous, 0, 0, 0);
        libc::pthread_sigmask(libc::SIG_SETMASK, &mask, std::ptr::null_mut());
    }
    result
}
