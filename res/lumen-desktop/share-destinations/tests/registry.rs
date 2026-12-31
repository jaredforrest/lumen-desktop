include!("../src/main.rs");
use std::os::unix::fs::symlink;
struct Fixture {
    root: tempfile::TempDir,
    file: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("literal $(no-command) ; name.txt");
        fs::write(&file, b"Original synthetic bytes").unwrap();
        Self { root, file }
    }
    fn config(&self, p: &Provider, edit: impl FnOnce(&mut Value)) {
        let path = p.executable.with_extension("json");
        let mut v: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        edit(&mut v);
        fs::write(path, serde_json::to_vec(&v).unwrap()).unwrap()
    }
    fn provider(&self, id: &str, state: &str) -> Provider {
        let executable = self.root.path().join(id);
        symlink(
            env!("CARGO_BIN_EXE_lumen-share-provider-fixture"),
            &executable,
        )
        .unwrap();
        let advert = json!({"schema":1,"generation":"fixture-epoch-1","label":format!("Synthetic {id}"),"state":state,
                "detail":"Choose synthetic recipient","actions":["files"]});
        fs::write(executable.with_extension("json"),
            serde_json::to_vec(&json!({"advertisement":advert.to_string(),
                    "request":self.root.path().join(format!("{id}.request")),
                    "outcome":json!({"schema":1,"state":"cancelled","detail":"Synthetic cancellation"}).to_string()}))
                .unwrap()).unwrap();
        Provider {
            id: id.into(),
            label: format!("Configured {id}"),
            executable,
            mode: "protocol".into(),
        }
    }
    fn request(&self, p: &Provider) -> Request {
        let m = self.file.metadata().unwrap();
        Request {
            id: p.id.clone(),
            fingerprint: describe(p).unwrap().fingerprint,
            files: vec![File {
                path: RawValue::from_string(serde_json::to_string(&self.file).unwrap()).unwrap(),
                device: m.dev().to_string(),
                inode: m.ino().to_string(),
            }],
        }
    }
    fn request_exists(&self, id: &str) -> bool {
        self.root.path().join(format!("{id}.request")).exists()
    }
}

#[path = "registry/compatibility.rs"]
mod compatibility;
#[path = "registry/discovery.rs"]
mod discovery_tests;
#[test]
fn diagnostic_flood_failure_are_bounded_and_reaped() {
    for behavior in ["diagnostic", "flood", "failure"] {
        let f = Fixture::new();
        let p = f.provider("first", "ready");
        let pid = f.root.path().join("pid");
        f.config(&p, |c| {
            c["behavior"] = json!(behavior);
            c["pid"] = json!(pid)
        });
        assert!(
            exchange(
                &p.executable,
                "share-describe",
                None,
                Duration::from_secs(1)
            )
            .is_err()
        );
        let id: u32 = fs::read_to_string(pid).unwrap().parse().unwrap();
        assert!(!Path::new(&format!("/proc/{id}")).exists());
    }
}
#[test]
fn blocked_stdin_and_forked_pipes_reap_before_return() {
    for behavior in ["nonreader", "descendant"] {
        let f = Fixture::new();
        let p = f.provider("first", "ready");
        let child = f.root.path().join("child");
        let pid = f.root.path().join("pid");
        f.config(&p, |c| {
            c["behavior"] = json!(behavior);
            c["pid"] = json!(pid);
            c["child"] = json!(child)
        });
        assert!(
            exchange(
                &p.executable,
                "share-files",
                Some(&vec![b'x'; LIMIT]),
                Duration::from_millis(180)
            )
            .is_err()
        );
        for path in [pid, child] {
            if path.exists() {
                let id: u32 = fs::read_to_string(path).unwrap().parse().unwrap();
                assert!(!Path::new(&format!("/proc/{id}")).exists())
            }
        }
    }
}
#[test]
fn duplicate_and_injected_outcomes_refused() {
    let f = Fixture::new();
    let p = f.provider("first", "ready");
    for raw in [
        "{\"schema\":1,\"state\":\"handoff\",\"detail\":\"no\"}",
        "{\"schema\":1,\"state\":\"completed\",\"state\":\"error\",\"detail\":\"no\"}",
    ] {
        f.config(&p, |c| c["outcome"] = json!(raw));
        assert!(invoke(std::slice::from_ref(&p), &f.request(&p)).is_err());
    }
}
fn subreaper_role() -> libc::c_int {
    let mut current: libc::c_int = 0;
    // SAFETY: prctl writes one int into a live, exclusively borrowed c_int.
    let result = unsafe { libc::prctl(libc::PR_GET_CHILD_SUBREAPER, &mut current, 0, 0, 0) };
    assert_eq!(result, 0);
    current
}
#[test]
fn scoped_subreaper_role_restored() {
    let f = Fixture::new();
    let p = f.provider("first", "ready");
    let old = subreaper_role();
    describe(&p).unwrap();
    assert_eq!(old, subreaper_role());
    f.config(&p, |c| c["behavior"] = json!("failure"));
    assert!(describe(&p).is_err());
    assert_eq!(old, subreaper_role());
}
#[test]
fn missing_configuration_empty_mutable_refused() {
    assert!(configured(None).unwrap().is_empty());
    let f = Fixture::new();
    assert!(configured(Some(f.file.clone())).is_err());
}
#[test]
fn real_interrupt_reaps_endpoint_and_preserves_original() {
    let f = Fixture::new();
    let p = f.provider("first", "ready");
    let pid = f.root.path().join("pid");
    f.config(&p, |c| {
        c["behavior"] = json!("hang");
        c["pid"] = json!(pid)
    });
    let executable = std::env::current_exe().unwrap();
    let test = Command::new(executable)
        .args(["--exact", "interrupt_child", "--ignored", "--nocapture"])
        .env("SHARE_TEST_ENDPOINT", &p.executable)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while !pid.exists() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    // SAFETY: the process is the spawned, unreaped test child. SIGTERM has no pointer argument.
    unsafe {
        libc::kill(test.id() as i32, libc::SIGTERM);
    }
    let output = test.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("unconfirmed"));
    let id: u32 = fs::read_to_string(pid).unwrap().parse().unwrap();
    assert!(!Path::new(&format!("/proc/{id}")).exists());
    assert_eq!(fs::read(&f.file).unwrap(), b"Original synthetic bytes");
}
#[test]
#[ignore = "Child process of real_interrupt_reaps_endpoint_and_preserves_original with private provider"]
fn interrupt_child() {
    // SAFETY: interrupt has the C signal handler ABI and touches only a static atomic.
    unsafe {
        libc::signal(libc::SIGTERM, interrupt as *const () as usize);
    }
    let endpoint = PathBuf::from(std::env::var_os("SHARE_TEST_ENDPOINT").unwrap());
    let error = exchange(&endpoint, "share-describe", None, Duration::from_secs(10)).unwrap_err();
    assert!(error.contains("unconfirmed"));
    println!("{error}");
}
