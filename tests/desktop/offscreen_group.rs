//! The fixture owns a fresh process_group(0) child until wait_with_output.
use std::{fs, io, process::Child, thread, time::Duration};

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

pub fn exited(child: &Child) -> io::Result<bool> {
    // try_wait would reap the leader, allowing its group number to be reused.
    // The comm field may contain parentheses and arbitrary non-UTF8 bytes.
    let stat = fs::read(format!("/proc/{}/stat", child.id()))?;
    let mut tail = stat.rsplitn(2, |byte| *byte == b')');
    Ok(tail.next().is_some_and(|fields| fields.starts_with(b" Z ")))
}

pub fn finish(child: &mut Child, polls: u32) -> io::Result<()> {
    let group = i32::try_from(child.id()).map_err(io::Error::other)?;
    if group <= 1 {
        return Err(io::Error::other("invalid offscreen group"));
    }
    let mut result = Ok(());
    for _ in 0..polls {
        match exited(child) {
            Ok(false) => thread::sleep(Duration::from_millis(10)),
            Ok(true) => break,
            Err(error) => {
                result = Err(error);
                break;
            }
        }
    }
    // SAFETY: Each spawn creates its own group. The unreaped leader reserves
    // this PID, so -group targets only that fixture and its remaining helpers.
    if unsafe { kill(-group, 9) } != 0 {
        child.kill()?;
    }
    if result.is_err() {
        child.wait()?;
    }
    result
}
