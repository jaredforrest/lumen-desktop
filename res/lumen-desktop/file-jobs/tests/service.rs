#[path = "fixtures/isolated.rs"]
mod isolated;
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::io::{BufRead, BufReader};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn request(bin: &str, runtime: &str, value: Value) -> Value {
    let mut child = Command::new(bin)
        .arg("request")
        .env("XDG_RUNTIME_DIR", runtime)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "{value}").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

struct Service(Option<Child>);
impl Drop for Service {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            // SAFETY: The fixture owns this unreaped child and sends a scalar termination signal.
            unsafe {
                libc::kill(child.id() as i32, libc::SIGTERM);
            }
            let _ = child.wait();
        }
    }
}

#[path = "service/restart.rs"]
mod restart;
#[path = "service/trash_client.rs"]
mod trash_client;
fn start_copy_service(bin: &str, root: &std::path::Path, runtime: &std::path::Path) -> Service {
    let mut service = Service(Some(
        Command::new(bin)
            .arg("serve")
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("XDG_STATE_HOME", root.join("state"))
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    ));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !runtime.join("lumen-file-operations.sock").exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    if !runtime.join("lumen-file-operations.sock").exists() {
        use std::io::Read;
        let child = service.0.as_mut().unwrap();
        let status = child.try_wait().unwrap();
        let mut error = String::new();
        if status.is_some() {
            child
                .stderr
                .as_mut()
                .unwrap()
                .read_to_string(&mut error)
                .unwrap();
        }
        panic!("service socket missing; status={status:?}; stderr={error}");
    }
    service
}
#[test]
fn client_exit_does_not_stop_running_job() {
    let bin = env!("CARGO_BIN_EXE_lumen-file-jobs");
    // Unix socket paths have a small fixed kernel limit; Nix build TMPDIRs can be long.
    let root = std::path::Path::new("/tmp").join(format!("lumen-fj-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let source = root.join("source");
    let target = root.join("target");
    let runtime = root.join("runtime");
    fs::create_dir(&source).unwrap();
    fs::create_dir(&target).unwrap();
    fs::create_dir(&runtime).unwrap();
    fs::write(source.join("payload"), b"retained").unwrap();
    let runtime_text = runtime.to_string_lossy().to_string();
    let mut service = start_copy_service(bin, &root, &runtime);
    let id = request(
        bin,
        &runtime_text,
        json!({"action":"job-start","operation":"copy","paths":[source],"destination":target}),
    )["job"]
        .as_str()
        .unwrap()
        .to_owned();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let state = request(bin, &runtime_text, json!({"action":"job-status"}));
        let job = state["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|job| job["id"] == id)
            .unwrap();
        if job["state"] == "complete" {
            break;
        }
        assert!(Instant::now() < deadline, "{job}");
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        fs::read(target.join("source/payload")).unwrap(),
        b"retained"
    );
    assert_eq!(fs::read(source.join("payload")).unwrap(), b"retained");
    let mut child = service.0.take().unwrap();
    // SAFETY: The service child is still owned here and is reaped after signaling.
    unsafe {
        libc::kill(child.id() as i32, libc::SIGTERM);
    }
    let status = child.wait().unwrap();
    assert!(status.success(), "{status:?}");
    assert!(!runtime.join("lumen-file-operations.sock").exists());
    fs::remove_dir_all(root).unwrap();
}
