//! Real service/client endpoints, isolated files and ordinary personal Trash recovery.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
struct Service {
    root: PathBuf,
    child: Child,
}
impl Service {
    fn new() -> Self {
        let uuid = fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap();
        let root = Path::new("/tmp").join(format!("lcu-{}", uuid.trim()));
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        for folder in ["runtime", "home", "source", "target", "state", "data"] {
            fs::create_dir(root.join(folder)).unwrap();
        }
        let child = Command::new(env!("CARGO_BIN_EXE_lumen-file-jobs"))
            .arg("serve")
            .env("HOME", root.join("home"))
            .env("XDG_RUNTIME_DIR", root.join("runtime"))
            .env("XDG_STATE_HOME", root.join("state"))
            .env("XDG_DATA_HOME", root.join("data"))
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let value = Self { root, child };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !value
            .root
            .join("runtime/lumen-file-operations.sock")
            .exists()
        {
            assert!(Instant::now() < deadline, "service readiness");
            thread::sleep(Duration::from_millis(5));
        }
        value
    }
    fn request(&self, value: Value) -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_lumen-file-jobs"))
            .arg("request")
            .env("XDG_RUNTIME_DIR", self.root.join("runtime"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{value}").unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "client failed");
        serde_json::from_slice(&output.stdout).unwrap()
    }
    fn state(&self) -> Value {
        self.request(json!({"action":"job-status"}))
    }
    fn run(&self, operation: &str, paths: &[PathBuf], conflict: &str) -> Value {
        let response=self.request(json!({"action":"job-start","operation":operation,"paths":paths,
                    "destination":self.root.join("target"),"conflict":conflict}));
        let id = response["job"].as_str().expect("job admitted");
        // Multi-item jobs perform a durable publish/history flush per item.
        // Keep individual Undo bounded separately from the 25-item retention case.
        let deadline = Instant::now() + Duration::from_secs(20 + 2 * paths.len() as u64);
        loop {
            let value = self.state();
            let job = value["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|job| job["id"] == id)
                .unwrap();
            if !["running", "cancelling"].contains(&job["state"].as_str().unwrap()) {
                return job.clone();
            }
            assert!(Instant::now() < deadline, "job deadline");
            thread::sleep(Duration::from_millis(5));
        }
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}
#[path = "copy_undo/recovery.rs"]
mod recovery;
#[path = "copy_undo/refusal.rs"]
mod refusal;
#[test]
fn endpoint_copy_history_retains_only_last_twenty_created_items() {
    let s = Service::new();
    let mut paths = Vec::new();
    for index in 0..25 {
        let path = s.root.join(format!("source/item-{index:02}"));
        fs::write(&path, b"source remains").unwrap();
        paths.push(path);
    }
    assert_eq!(s.run("copy", &paths, "skip")["state"], "complete");
    for index in (5..25).rev() {
        assert_eq!(
            s.state()["undoLabel"],
            format!("Undo Copy of “item-{index:02}”")
        );
        assert_eq!(s.run("undo", &[], "skip")["state"], "complete");
    }
    assert_eq!(s.state()["canUndo"], false);
    for index in 0..25 {
        assert!(paths[index].exists());
        assert_eq!(
            s.root.join(format!("target/item-{index:02}")).exists(),
            index < 5
        );
    }
}
#[test]
fn endpoint_ineligible_copy_preserves_named_earlier_undo() {
    let s = Service::new();
    let first = s.root.join("source/earlier");
    fs::write(&first, b"eligible").unwrap();
    assert_eq!(s.run("copy", &[first], "skip")["state"], "complete");
    let large = s.root.join("source/large");
    fs::File::create(&large)
        .unwrap()
        .set_len(65 * 1024 * 1024)
        .unwrap();
    let result = s.run("copy", &[large], "skip");
    assert_eq!(result["state"], "complete");
    assert!(
        result["undoWarning"]
            .as_str()
            .unwrap()
            .contains("Earlier eligible")
    );
    assert_eq!(s.state()["undoLabel"], "Undo Copy of “earlier”");
    assert_eq!(s.run("undo", &[], "skip")["state"], "complete");
    assert!(s.root.join("target/large").exists());
    assert!(!s.root.join("target/earlier").exists());
}
#[test]
fn endpoint_copy_undo_uses_trash_and_existing_put_back() {
    let s = Service::new();
    let source = s.root.join("source/a");
    fs::write(&source, b"original").unwrap();
    assert_eq!(
        s.run("copy", &[source.clone()], "skip")["state"],
        "complete"
    );
    assert_eq!(
        s.state()["canUndo"],
        true,
        "successful eligible Copy has an Undo record"
    );
    assert_eq!(s.state()["undoKind"], "copy");
    assert_eq!(s.state()["undoLabel"], "Undo Copy of “a”");
    let result = s.run("undo", &[], "skip");
    assert_eq!(result["state"], "complete", "{result}");
    assert!(!s.root.join("target/a").exists());
    assert_eq!(fs::read(&source).unwrap(), b"original");
    let recovered = PathBuf::from(
        result["recoveryPath"]
            .as_str()
            .expect("ordinary Trash recovery path"),
    );
    assert_eq!(fs::read(&recovered).unwrap(), b"original");
    let id = recovered.file_name().unwrap().to_str().unwrap();
    assert!(
        s.root
            .join(format!("data/Trash/info/{id}.trashinfo"))
            .is_file()
    );
    assert_eq!(s.run("restore", &[recovered], "skip")["state"], "complete");
    assert_eq!(fs::read(s.root.join("target/a")).unwrap(), b"original");
    assert_eq!(fs::read(source).unwrap(), b"original");
}
