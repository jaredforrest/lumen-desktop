//! Bounded synchronous child groups, following the sharing transport ownership model.
use std::{
    fs,
    io::Read,
    os::{
        fd::AsRawFd,
        unix::{fs::OpenOptionsExt, process::CommandExt},
    },
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
static INTERRUPTED: AtomicBool = AtomicBool::new(false);
extern "C" fn interrupted(_: i32) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}
pub fn install_interrupts() {
    // SAFETY: The static C signal handler only stores to a lock-free atomic flag.
    unsafe {
        libc::signal(libc::SIGINT, interrupted as *const () as libc::sighandler_t);
        libc::signal(
            libc::SIGTERM,
            interrupted as *const () as libc::sighandler_t,
        );
        libc::signal(libc::SIGHUP, interrupted as *const () as libc::sighandler_t);
    }
}
pub struct Reply {
    pub stdout: Vec<u8>,
    pub success: bool,
}
pub fn run(program: &str, args: &[&str], budget: Duration, diagnostic: &Path) -> Result<Reply> {
    let mut command = Command::new(program);
    command.args(args);
    execute(command, budget, diagnostic)
}

mod capture;
use std::process::Child;
pub fn execute(command: Command, budget: Duration, diagnostic: &Path) -> Result<Reply> {
    let (mut child, previous) = spawn(command)?;
    let pid = child.id() as i32;
    let mut stderr = Vec::new();

    let result = capture::collect(&mut child, pid, budget, &mut stderr);
    let clean = cleanup(&mut child, pid, previous);
    if !stderr.is_empty() {
        let temp = diagnostic.with_extension(format!("{}.next", std::process::id()));
        if let Ok(mut file) = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)
        {
            use std::io::Write;
            let _ = file.write_all(&stderr);
            let _ = file.sync_all();
            let _ = fs::rename(&temp, diagnostic);
        }
        let _ = fs::remove_file(temp);
    }
    clean?;
    result
}

fn spawn(mut command: Command) -> Result<(Child, libc::c_int)> {
    let mut previous = 0;
    // SAFETY: GET writes an int through the exclusive previous pointer.
    if unsafe { libc::prctl(libc::PR_GET_CHILD_SUBREAPER, &mut previous, 0, 0, 0) } != 0
        // SAFETY: SET accepts the scalar enable flag and unused arguments are zero.
        || unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } != 0
    {
        return Err("Cannot own settings provider descendants".into());
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // SAFETY: The child only calls setsid and captures errno without allocating before exec.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    let child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            // SAFETY: Restore the saved scalar subreaper flag on spawn failure.
            unsafe {
                libc::prctl(libc::PR_SET_CHILD_SUBREAPER, previous, 0, 0, 0);
            }
            return Err(format!("Settings provider could not start: {error}"));
        }
    };
    Ok((child, previous))
}
fn cleanup(child: &mut Child, pid: i32, previous: libc::c_int) -> Result<()> {
    // Keep the leader unreaped until the group is retired, preventing PID reuse.
    // SAFETY: setsid made this unreaped child the leader of its own process group.
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
    let reaped = child
        .wait()
        .map_err(|_| "Could not reap settings provider".to_owned());
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut clean = reaped.map(|_| ());
    loop {
        // SAFETY: The negative group ID selects our provider descendants and null discards status.
        let result = unsafe { libc::waitpid(-pid, std::ptr::null_mut(), libc::WNOHANG) };
        if result < 0 {
            if std::io::Error::last_os_error().raw_os_error() != Some(libc::ECHILD) {
                clean = Err("Could not reap settings descendants".into());
            }
            break;
        }
        if result == 0 {
            if Instant::now() >= deadline {
                clean = Err("Settings descendants did not finish cleanup".into());
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    // SAFETY: Restore the kernel-provided subreaper flag with no pointer arguments.
    unsafe {
        libc::prctl(libc::PR_SET_CHILD_SUBREAPER, previous, 0, 0, 0);
    }
    clean
}
#[cfg(test)]
mod tests;
