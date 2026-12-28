use super::*;

pub(super) fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(Some(v)) = probe() {
            return Ok(v);
        }
        if Instant::now() >= end {
            return Err(fail(format!("Timed out: {label}")));
        }
        thread::sleep(Duration::from_millis(30));
    }
}
pub(super) fn nodes<'a>(n: &'a Value, out: &mut Vec<&'a Value>) {
    out.push(n);
    for field in ["nodes", "floating_nodes"] {
        if let Some(children) = n[field].as_array() {
            for child in children {
                nodes(child, out)
            }
        }
    }
}

pub(super) fn monotonic_ns() -> u128 {
    let mut value = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut value);
    }
    value.tv_sec as u128 * 1_000_000_000 + value.tv_nsec as u128
}
pub(super) fn integer(v: &Value) -> Result<i64> {
    v.as_i64()
        .ok_or_else(|| fail(format!("Expected integer: {v}")))
}
pub(super) fn first_file(root: &Path, prefix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(prefix))
        }))
}
