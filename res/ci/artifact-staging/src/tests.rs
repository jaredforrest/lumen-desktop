use super::*;
use std::{
    os::unix::{
        fs::{PermissionsExt, symlink},
        net::UnixListener,
    },
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = env::temp_dir().join(format!(
            "lumen-artifact-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
use super::traversal::open_child;
mod budgets;
fn create_links(root: &Path) -> Result<()> {
    fs::write(root.join("outside-secret"), "MUST NOT READ")?;
    symlink(
        root.join("outside-secret"),
        root.join("artifacts/owned-case/external"),
    )?;
    symlink(
        "/nonexistent-must-not-resolve",
        root.join("artifacts/owned-case/dangling"),
    )?;
    symlink(root, root.join("artifacts/owned-case/loop"))?;
    Ok(())
}
#[test]
fn real_socket_and_external_links_never_enter_snapshot() -> Result<()> {
    let f = Fixture::new();
    let root = &f.0;
    fs::create_dir_all(root.join("artifacts/owned-case/nested"))?;
    let file = root.join("artifacts/owned-case/nested/frame.bin");
    fs::write(&file, [0, 1, 255, 10])?;
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640))?;
    create_links(root)?;
    let _socket = UnixListener::bind(root.join("artifacts/owned-case/runtime.sock"))?;
    fs::create_dir(root.join("artifacts/excluded"))?;
    fs::write(root.join("artifacts/excluded/not-in-policy"), "EXCLUDED")?;
    let out = root.join("upload/backend");
    let report = stage(
        root,
        "artifacts/owned-*\nartifacts/owned-case\n",
        &out,
        Limits::default(),
    )?;
    assert_eq!(
        (report.files, report.bytes, report.skipped.len()),
        (1, 4, 4)
    );
    assert_eq!(
        fs::read(out.join("artifacts/owned-case/nested/frame.bin"))?,
        [0, 1, 255, 10]
    );
    assert_eq!(
        fs::metadata(out.join("artifacts/owned-case/nested/frame.bin"))?
            .permissions()
            .mode()
            & 0o777,
        0o640
    );
    assert!(!out.join("artifacts/excluded").exists());
    for name in ["external", "dangling", "loop", "runtime.sock"] {
        assert!(fs::symlink_metadata(out.join("artifacts/owned-case").join(name)).is_err());
    }
    assert!(
        report
            .skipped
            .iter()
            .any(|line| line == "socket\t\"artifacts/owned-case/runtime.sock\"")
    );
    assert!(
        report
            .skipped
            .iter()
            .any(|line| line == "symlink\t\"artifacts/owned-case/external\"")
    );
    assert_eq!(
        fs::read_to_string(root.join("outside-secret"))?,
        "MUST NOT READ"
    );
    assert!(root.join("artifacts/owned-case/runtime.sock").exists());
    Ok(())
}
#[test]
fn descriptor_ownership_rejects_leaf_links_and_keeps_original_parent() -> Result<()> {
    let f = Fixture::new();
    fs::create_dir(f.0.join("parent"))?;
    fs::create_dir(f.0.join("external"))?;
    fs::write(f.0.join("parent/file"), "INSIDE")?;
    fs::write(f.0.join("external/file"), "EXTERNAL MUST NOT READ")?;
    let parent = fs::File::open(f.0.join("parent"))?;
    fs::rename(f.0.join("parent"), f.0.join("captured-parent"))?;
    symlink(f.0.join("external"), f.0.join("parent"))?;
    let mut content = String::new();
    open_child(&parent, OsStr::new("file"), libc::O_RDONLY)?.read_to_string(&mut content)?;
    assert_eq!(content, "INSIDE");
    let captured = open_child(&parent, OsStr::new("file"), libc::O_PATH)?;
    fs::remove_file(f.0.join("captured-parent/file"))?;
    symlink(f.0.join("external/file"), f.0.join("captured-parent/file"))?;
    assert!(captured.metadata()?.is_file());
    assert_eq!(
        open_child(&parent, OsStr::new("file"), libc::O_RDONLY)
            .unwrap_err()
            .raw_os_error(),
        Some(libc::ELOOP)
    );
    Ok(())
}
#[test]
fn empty_missing_and_special_only_inputs_fail_without_publishing() -> Result<()> {
    let f = Fixture::new();
    let out = f.0.join("upload/backend");
    for _ in 0..2 {
        assert!(
            stage(&f.0, "artifacts/case", &out, Limits::default())
                .unwrap_err()
                .to_string()
                .contains("No regular fixture evidence")
        );
        assert!(!out.exists());
        fs::create_dir_all(f.0.join("artifacts/case"))?;
    }
    let _socket = UnixListener::bind(f.0.join("artifacts/case/runtime.sock"))?;
    assert!(
        stage(&f.0, "artifacts/case", &out, Limits::default())
            .unwrap_err()
            .to_string()
            .contains("1 special entries")
    );
    assert!(!out.exists());
    Ok(())
}
#[test]
fn rejected_output_does_not_create_original_artifact_directories() -> Result<()> {
    let f = Fixture::new();
    fs::create_dir_all(f.0.join("artifacts/case"))?;
    fs::write(f.0.join("artifacts/case/file"), "UNCHANGED")?;
    symlink(f.0.join("artifacts/case"), f.0.join("output-link"))?;
    for out in [
        f.0.join("artifacts/case/direct/new"),
        f.0.join("output-link/indirect/new"),
    ] {
        assert!(
            stage(&f.0, "artifacts/case", &out, Limits::default())
                .unwrap_err()
                .to_string()
                .contains("outside")
        );
    }
    assert!(!f.0.join("artifacts/case/direct").exists());
    assert!(!f.0.join("artifacts/case/indirect").exists());
    assert_eq!(
        fs::read_to_string(f.0.join("artifacts/case/file"))?,
        "UNCHANGED"
    );
    Ok(())
}
