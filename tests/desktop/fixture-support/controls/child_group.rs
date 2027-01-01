//! Stop a subprocess launched as its own process group, then reap the leader.
use std::process::Child;
use std::time::{Duration, Instant};

pub(crate) fn signal(child: &mut Child, signal: libc::c_int) -> bool {
    let Ok(group) = libc::pid_t::try_from(child.id()) else {
        return false;
    };
    if group <= 1 || !matches!(child.try_wait(), Ok(None)) {
        return false;
    }
    // SAFETY: Launch uses process_group(0) or setsid, so the unreaped child
    // identifies its own group. Only SIGTERM and SIGKILL are passed here.
    unsafe { libc::killpg(group, signal) == 0 }
}

pub(crate) fn stop(child: &mut Child, grace: Duration) {
    if !signal(child, libc::SIGTERM) {
        return;
    }
    let end = Instant::now() + grace;
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() > end {
            if signal(child, libc::SIGKILL) {
                let _ = child.wait();
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    #[test]
    fn stops_a_private_group_and_accepts_a_reaped_child() -> std::io::Result<()> {
        let mut child = Command::new("sleep").arg("20").process_group(0).spawn()?;
        stop(&mut child, Duration::from_secs(1));
        let status = child
            .try_wait()?
            .ok_or_else(|| std::io::Error::other("fixture is still running"))?;
        assert!(!status.success());
        stop(&mut child, Duration::ZERO);
        assert_eq!(child.try_wait()?, Some(status));
        Ok(())
    }
}
