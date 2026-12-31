use super::*;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::time::Duration;

fn root() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "lumen-trash-plan-{}-{}",
        std::process::id(),
        token().unwrap()
    ));
    fs::create_dir(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    fs::create_dir(path.join("files")).unwrap();
    fs::create_dir(path.join("info")).unwrap();
    fs::set_permissions(path.join("files"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(path.join("info"), fs::Permissions::from_mode(0o700)).unwrap();
    path
}

fn item(root: &Path, item: &str) -> PathBuf {
    let path = root.join("files").join(item);
    fs::write(&path, b"kept").unwrap();
    fs::write(
        root.join("info").join(format!("{item}.trashinfo")),
        format!("[Trash Info]\nPath=/home/test/{item}\n"),
    )
    .unwrap();
    path
}

fn finished(engine: &Trash) -> Value {
    let deadline = Instant::now() + Duration::from_secs(5);
    while engine.busy() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert!(!engine.busy(), "Trash worker did not finish");
    engine.status().unwrap()["operations"][0].clone()
}

mod recovery;
mod rollback;
mod selection;

#[test]
fn interrupted_state_blocks_confirmation_and_other_jobs() {
    let root = root();
    let path = item(&root, "kept");
    let engine = Arc::new(Trash::new_at(root.clone()).unwrap());
    let plan = engine.prepare(&json!("empty"), None).unwrap();
    let interrupted = Arc::clone(&engine);
    assert!(
        thread::spawn(move || {
            let _guard = interrupted.inner.lock().unwrap();
            panic!("simulate interrupted state update");
        })
        .join()
        .is_err()
    );
    assert!(engine.status().is_err());
    assert!(engine.busy());
    assert!(engine.confirm(&plan["token"], false).is_err());
    engine.close();
    assert_eq!(fs::read(path).unwrap(), b"kept");
    fs::remove_dir_all(root).unwrap();
}
