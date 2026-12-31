use super::{
    AsRawFd, Bridge, CHILD_PID, Command, Duration, ExitStatusExt, File, OpenOptions, Ordering,
    Path, ProfileResult, UNIX_EPOCH, atomic, fs, json, load, object, preferences, thread,
};
fn lock(path: &Path) -> ProfileResult<File> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(file)
}

fn alive(pid: i32) -> bool {
    pid > 0 && unsafe { libc::kill(pid, 0) } == 0
}

fn running(registry: &Path, exclude: Option<i32>) -> ProfileResult<Vec<i32>> {
    Ok(load(registry)?["pids"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|value| value.as_i64().and_then(|n| i32::try_from(n).ok()))
                .filter(|pid| Some(*pid) != exclude && alive(*pid))
                .collect()
        })
        .unwrap_or_default())
}

extern "C" fn forward(signal: i32) {
    let pid = CHILD_PID.load(Ordering::Relaxed);
    if pid > 0 {
        unsafe {
            libc::kill(pid, signal);
        }
    }
}

fn stamp(bridge: &Bridge) -> ProfileResult<Vec<(String, Option<u128>, Option<u64>)>> {
    object(&bridge.policies)?
        .keys()
        .map(|name| {
            let path = bridge.profile.join(name);
            match fs::metadata(&path) {
                Ok(metadata) => Ok((
                    name.clone(),
                    Some(
                        metadata
                            .modified()
                            .map_err(|error| error.to_string())?
                            .duration_since(UNIX_EPOCH)
                            .map_err(|error| error.to_string())?
                            .as_nanos(),
                    ),
                    Some(metadata.len()),
                )),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    Ok((name.clone(), None, None))
                }
                Err(error) => Err(error.to_string()),
            }
        })
        .collect()
}

pub(super) fn process_profile(
    bridge: &Bridge,
    registry: &Path,
    lockfile: &Path,
    binary: &str,
    args: &[String],
) -> ProfileResult<i32> {
    let _guard = lock(lockfile)?;
    let prior = running(registry, None)?;
    if prior.is_empty() {
        bridge.prepare()?;
    }
    let mut child = Command::new(binary)
        .args(args)
        .spawn()
        .map_err(|error| error.to_string())?;
    let pid = i32::try_from(child.id()).map_err(|error| error.to_string())?;
    let mut pids = prior;
    pids.push(pid);
    atomic(registry, &json!({"pids":pids}))?;
    drop(_guard);
    CHILD_PID.store(pid, Ordering::Relaxed);
    unsafe {
        libc::signal(libc::SIGTERM, forward as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, forward as *const () as libc::sighandler_t);
    }

    let status = monitor(bridge, &mut child)?;
    let _guard = lock(lockfile)?;
    let remaining = running(registry, Some(pid))?;
    atomic(registry, &json!({"pids":remaining}))?;
    let proposed = bridge.collect()?;
    if !remaining.is_empty() {
        return Ok(status);
    }
    preferences::finish(bridge, proposed, status)
}
fn monitor(bridge: &Bridge, child: &mut std::process::Child) -> ProfileResult<i32> {
    let mut previous = None;
    while child
        .try_wait()
        .map_err(|error| error.to_string())?
        .is_none()
    {
        let current = stamp(bridge)?;
        if previous.as_ref() != Some(&current) {
            match bridge.collect() {
                Ok(_) => previous = Some(current),
                Err(error) if error.contains("Unclassified") => previous = Some(current),
                Err(_) => (), // The native application may still be writing JSON.
            }
        }
        thread::sleep(Duration::from_millis(250));
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    CHILD_PID.store(0, Ordering::Relaxed);
    let status = status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(1));
    Ok(status)
}
