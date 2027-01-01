use super::*;
use std::os::fd::AsRawFd;
#[test]
fn reopening_preserves_both_owners_and_refuses_malformed_state_without_replacing_it() {
    let root = env::temp_dir().join(format!(
        "lumen-owned-two-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let store = Store::new(Some(root.clone()));
    let settings = json!({"output":"HEADLESS-1","x":20,"y":30,"width":800,"height":600});
    let calendar = json!({"output":"HEADLESS-2","x":40,"y":50,"width":640,"height":480});
    assert!(store.put("settings.main", &settings).unwrap());
    assert!(
        Store::new(Some(root.clone()))
            .put("calendar.main", &calendar)
            .unwrap()
    );
    assert_eq!(store.get("settings.main").unwrap(), Some(settings.clone()));
    assert_eq!(store.get("calendar.main").unwrap(), Some(calendar));
    assert_eq!(fs::metadata(&root).unwrap().mode() & 0o777, 0o700);
    let path = root.join("placements.json");
    assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
    for bad in [
        b"{".to_vec(),
        json!({"version":true,"owners":{}}).to_string().into_bytes(),
        json!({"version":1,"owners":{"foreign":settings}})
            .to_string()
            .into_bytes(),
    ] {
        fs::write(&path, &bad).unwrap();
        assert!(store.put("calendar.main", &settings).is_err());
        assert_eq!(fs::read(&path).unwrap(), bad);
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn symlink_fifo_and_oversized_state_are_rejected_without_following_or_blocking() {
    let root = env::temp_dir().join(format!(
        "lumen-owned-unsafe-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let store = Store::new(Some(root.join("state")));
    assert_eq!(store.get("settings.main").unwrap(), None);
    let target = root.join("target");
    fs::write(&target, b"untouched").unwrap();
    let path = store.directory.join("placements.json");
    std::os::unix::fs::symlink(&target, &path).unwrap();
    assert!(store.get("settings.main").is_err());
    assert_eq!(fs::read(&target).unwrap(), b"untouched");
    fs::remove_file(&path).unwrap();
    let name = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    let start = Instant::now();
    assert!(store.get("settings.main").is_err());
    assert!(start.elapsed() < Duration::from_millis(500));
    fs::remove_file(&path).unwrap();
    fs::write(&path, vec![b' '; MAX_BYTES as usize + 1]).unwrap();
    fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
    assert!(store.get("settings.main").is_err());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn locked_state_returns_bounded_busy_error() {
    let root = env::temp_dir().join(format!(
        "lumen-owned-lock-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let store = Store::new(Some(root.clone()));
    assert_eq!(store.get("settings.main").unwrap(), None);
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .open(root.join(".placements.lock"))
        .unwrap();
    assert_eq!(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0
    );
    let start = Instant::now();
    assert!(store.get("settings.main").unwrap_err().contains("busy"));
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_UN) }, 0);
    let _ = fs::remove_dir_all(root);
}
