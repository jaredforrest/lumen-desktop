use std::{
    fs, thread,
    time::{Duration, Instant},
};
unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
    fn prctl(option: i32, ...) -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
}
pub struct Subreaper(i32);
impl Subreaper {
    pub fn new() -> std::io::Result<Self> {
        let mut previous = 0_i32;
        if unsafe { prctl(37, &mut previous as *mut i32) } != 0 || unsafe { prctl(36, 1_i32) } != 0
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self(previous))
    }
}
impl Drop for Subreaper {
    fn drop(&mut self) {
        unsafe {
            prctl(36, self.0);
        }
    }
}
pub fn reap_providers(
    root: &std::path::Path,
    group: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let identities = fs::read_to_string(root.join("identities")).unwrap_or_default();
    let mut diagnostics = String::new();
    for line in identities.lines() {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 2 {
            return Err("Malformed owned provider identity ledger".into());
        }
        let pid = fields[0].parse::<i32>()?;
        let start = fields[1].parse::<u64>()?;
        let end = Instant::now() + Duration::from_secs(2);
        let mut signalled = false;
        loop {
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
            diagnostics.push_str(&format!("pid={pid} expectedStart={start} stat={stat}\n"));
            fs::write(root.join("teardown-proc-stat.log"), &diagnostics)?;
            let mut status = 0;
            let waited = unsafe { waitpid(pid, &mut status, 1) };
            if waited == pid {
                break;
            }
            if waited < 0 {
                if !std::path::Path::new(&format!("/proc/{pid}")).exists() {
                    break;
                }
                return Err(format!("Recorded provider {pid} still exists but is not an adopted child; refusing to \
                    signal it. {diagnostics}").into());
            }
            verify_identity(&stat, group, start, &diagnostics)?;
            if !signalled {
                if unsafe { kill(pid, 9) } != 0 {
                    return Err(std::io::Error::last_os_error().into());
                }
                signalled = true;
            }
            if Instant::now() >= end {
                return Err(format!("Owned provider reap deadline exceeded. {diagnostics}").into());
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            !std::path::Path::new(&format!("/proc/{pid}")).exists(),
            "Owned provider remains after exact waitpid: {diagnostics}"
        );
    }
    Ok(())
}
fn verify_identity(
    stat: &str,
    group: u32,
    start: u64,
    diagnostics: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    // An unreaped direct child cannot have its PID reused. Still bind
    // the adopted process to the stub's captured start time and group
    // before signalling; unrelated processes are never targeted.
    let values = stat
        .rsplit_once(')')
        .ok_or("Owned provider stat missing")?
        .1
        .split_whitespace()
        .collect::<Vec<_>>();
    if values.get(1).and_then(|s| s.parse::<u32>().ok()) != Some(std::process::id())
        || values.get(2).and_then(|s| s.parse::<u32>().ok()) != Some(group)
        || values.get(19).and_then(|s| s.parse::<u64>().ok()) != Some(start)
    {
        return Err(format!(
            "Adopted provider identity changed; refusing to signal it. {diagnostics}"
        )
        .into());
    }
    Ok(())
}
