use super::directory::process_start;
use super::*;
use std::os::unix::fs::MetadataExt;

fn identity(_: &Path, info: &Metadata) -> Result<String, String> {
    Ok(format!(
        "{}:{}:{}:{}",
        info.dev(),
        info.ino(),
        info.len(),
        info.ctime_nsec()
    ))
}
fn validate(path: &Path, expected: &str) -> Result<(), String> {
    if identity(
        path,
        &fs::symlink_metadata(path).map_err(|error| error.to_string())?,
    )? == expected
    {
        Ok(())
    } else {
        Err("changed".into())
    }
}

#[test]
fn retained_copy_survives_release_until_last_ui_lease() {
    let runtime = tempfile::tempdir().unwrap();
    fs::set_permissions(runtime.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let source = runtime.path().join("source.txt");
    fs::write(&source, "private fixture").unwrap();
    let key = identity(&source, &fs::metadata(&source).unwrap()).unwrap();
    let snapshots =
        Snapshots::new_with_runtime(identity, validate, Some(runtime.path().to_owned())).unwrap();
    let one = snapshots.begin().unwrap();
    let two = snapshots.begin().unwrap();
    let copy = snapshots.capture(&source, &key, Some(&one)).unwrap();
    snapshots.retain(&two, &key).unwrap();
    assert_eq!(fs::read_to_string(&copy).unwrap(), "private fixture");
    assert!(snapshots.release(&one));
    assert!(copy.exists());
    assert!(snapshots.release(&two));
    assert!(!copy.exists());
}

#[test]
fn pin_drains_after_retirement() {
    let snapshots = Snapshots::new(identity, validate).unwrap();
    let lease = snapshots.begin().unwrap();
    let guard = snapshots.pin(&lease).unwrap();
    assert!(!snapshots.release(&lease));
    assert!(!snapshots.wait_released(&lease, Duration::from_millis(1)));
    drop(guard);
    assert!(snapshots.wait_released(&lease, Duration::from_millis(1)));
}

#[test]
fn stale_snapshot_owner_is_pruned_without_touching_live_or_unrelated_directories() {
    let runtime = tempfile::tempdir().unwrap();
    fs::set_permissions(runtime.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let base = runtime
        .path()
        .join(format!("lumen-preview-snapshots-{}", unsafe {
            libc::geteuid()
        }));
    fs::create_dir(&base).unwrap();
    fs::set_permissions(&base, fs::Permissions::from_mode(0o700)).unwrap();
    let pid = std::process::id();
    let start = process_start(pid).unwrap().unwrap();
    let live = base.join(format!("{pid}-{start}-live0001"));
    let stale = base.join(format!("{pid}-{}-dead0001", start + 1));
    let unrelated = base.join("unrelated");
    for path in [&live, &stale, &unrelated] {
        fs::create_dir(path).unwrap();
    }
    fs::write(live.join("leased"), "live").unwrap();
    let source = runtime.path().join("source.txt");
    fs::write(&source, "source").unwrap();
    let key = identity(&source, &fs::metadata(&source).unwrap()).unwrap();
    let snapshots =
        Snapshots::new_with_runtime(identity, validate, Some(runtime.path().to_owned())).unwrap();
    let retained = snapshots.capture(&source, &key, None).unwrap();
    assert!(retained.exists());
    assert!(live.exists());
    assert!(!stale.exists());
    assert!(unrelated.exists());
    assert_eq!(fs::read_to_string(live.join("leased")).unwrap(), "live");
    snapshots.close().unwrap();
}

#[test]
fn interrupted_preview_never_reports_release_or_panics_on_pin_drop() {
    let snapshots = Snapshots::new(identity, validate).unwrap();
    let lease = snapshots.begin().unwrap();
    let pin = snapshots.pin(&lease).unwrap();
    let failure = std::panic::catch_unwind(|| {
        let _guard = snapshots.state.lock();
        panic!("interrupted preview worker");
    });
    assert!(failure.is_err());
    drop(pin);
    assert_eq!(snapshots.begin().unwrap_err().reason, "provider_failure");
    assert!(!snapshots.release(&lease));
    assert!(!snapshots.wait_released(&lease, Duration::ZERO));
    assert_eq!(snapshots.close().unwrap_err().reason, "provider_failure");
}
