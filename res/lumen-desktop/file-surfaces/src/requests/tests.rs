use super::*;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};

fn identity(_: &Path, info: &Metadata) -> Result<String, String> {
    Ok(format!("{}:{}:{}", info.dev(), info.ino(), info.len()))
}
fn validate(path: &Path, expected: &str) -> Result<(), String> {
    if identity(
        path,
        &fs::metadata(path).map_err(|error| error.to_string())?,
    )? == expected
    {
        Ok(())
    } else {
        Err("changed".into())
    }
}

#[test]
fn source_handover_keeps_only_next_request_source() {
    let runtime = tempfile::tempdir().unwrap();
    fs::set_permissions(runtime.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let source = runtime.path().join("document.pdf");
    let first = runtime.path().join("first.png");
    let second = runtime.path().join("second.png");
    for (path, text) in [(&source, "source"), (&first, "first"), (&second, "second")] {
        fs::write(path, text).unwrap();
    }
    let resources = Arc::new(
        Snapshots::new_with_runtime(identity, validate, Some(runtime.path().to_owned())).unwrap(),
    );
    let requests = PreviewRequests::new(resources.clone()).unwrap();
    let source_key = identity(&source, &fs::metadata(&source).unwrap()).unwrap();
    requests.register(1, Some(&source_key)).unwrap();
    let retained;
    let raster;
    {
        let (lease, _pin) = requests.work(1).unwrap();
        retained = resources
            .capture(&source, &source_key, Some(&lease))
            .unwrap();
        requests.retain_source(1, &source_key).unwrap();
        let key = identity(&first, &fs::metadata(&first).unwrap()).unwrap();
        raster = resources.capture(&first, &key, Some(&lease)).unwrap();
        requests.finish(1, std::slice::from_ref(&raster)).unwrap();
    }
    requests
        .retire(&[1], Some(&source_key), Duration::from_secs(1), true)
        .unwrap();
    assert!(retained.exists());
    assert!(!raster.exists());
    requests.register(2, Some(&source_key)).unwrap();
    let next;
    {
        let (lease, _pin) = requests.work(2).unwrap();
        assert_eq!(
            resources
                .capture(&source, &source_key, Some(&lease))
                .unwrap(),
            retained
        );
        requests.retain_source(2, &source_key).unwrap();
        let key = identity(&second, &fs::metadata(&second).unwrap()).unwrap();
        next = resources.capture(&second, &key, Some(&lease)).unwrap();
        requests.finish(2, std::slice::from_ref(&next)).unwrap();
    }
    requests
        .retire(&[2], None, Duration::from_secs(1), true)
        .unwrap();
    assert!(!retained.exists());
    assert!(!next.exists());
}

#[test]
fn interrupted_request_cannot_grant_or_reuse_a_lease() {
    let snapshots = Snapshots::new(identity, validate).unwrap();
    let requests = PreviewRequests::new(Arc::new(snapshots)).unwrap();
    requests.register(1, None).unwrap();
    let failure = std::panic::catch_unwind(|| {
        let _guard = requests.state.lock();
        panic!("interrupted registration");
    });
    assert!(failure.is_err());
    assert_eq!(requests.register(2, None).unwrap_err().reason, "provider_failure");
    assert!(requests.work(1).is_err());
    assert!(requests.retire(&[1], None, Duration::ZERO, true).is_err());
}
