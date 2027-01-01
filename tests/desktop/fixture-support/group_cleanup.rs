//! Children launched with process_group(0) each lead their own group.
use std::process::Child;
use std::time::{Duration, Instant};

fn signal(child: &mut Child, signal: libc::c_int) -> bool {
    let Ok(group) = libc::pid_t::try_from(child.id()) else {
        return false;
    };
    if group <= 1 || !matches!(child.try_wait(), Ok(None)) {
        return false;
    }
    // SAFETY: The group ID is the still-unreaped leader's PID. Both callers
    // use valid Linux signals, and neither zero nor a special PID can pass.
    unsafe { libc::killpg(group, signal) == 0 }
}

pub(crate) fn stop(children: &mut [Child], grace: Duration) {
    // Notify every group before waiting for any one leader.
    for child in children.iter_mut().rev() {
        signal(child, libc::SIGTERM);
    }
    for child in children.iter_mut().rev() {
        let deadline = Instant::now() + grace;
        while matches!(child.try_wait(), Ok(None)) {
            if Instant::now() >= deadline {
                if signal(child, libc::SIGKILL) {
                    let _ = child.wait();
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    #[test]
    fn reaps_live_leaders_and_preserves_completed_status() -> std::io::Result<()> {
        let mut first = Command::new("true").process_group(0).spawn()?;
        let status = first.wait()?;
        let second = Command::new("sleep").arg("20").process_group(0).spawn()?;
        let mut leaders = [first, second];
        stop(&mut leaders, Duration::from_secs(1));
        assert_eq!(leaders[0].try_wait()?, Some(status));
        assert!(leaders[1].try_wait()?.is_some_and(|s| !s.success()));
        Ok(())
    }
}
