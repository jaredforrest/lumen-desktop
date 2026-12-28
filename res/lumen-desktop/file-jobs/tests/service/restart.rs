use super::*;
struct TrashClient {
    process: Child,
    output: BufReader<ChildStdout>,
}

impl TrashClient {
    fn start(bin: &str, root: &std::path::Path) -> Self {
        let runtime = root.join("runtime");
        let mut process = Command::new(bin)
            .arg("trash-client")
            .env("HOME", root.join("home"))
            .env("XDG_RUNTIME_DIR", runtime)
            .env("XDG_DATA_HOME", root.join("data"))
            .env("XDG_STATE_HOME", root.join("state"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(process.stdout.take().unwrap());
        Self { process, output }
    }

    fn send(&mut self, value: Value) -> Value {
        writeln!(self.process.stdin.as_mut().unwrap(), "{value}").unwrap();
        let mut pollfd = libc::pollfd {
            fd: self.output.get_ref().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        assert_eq!(
            unsafe { libc::poll(&mut pollfd, 1, 3000) },
            1,
            "Trash client response timed out"
        );
        let mut line = String::new();
        assert!(
            self.output.read_line(&mut line).unwrap() > 0,
            "Trash client closed early"
        );
        serde_json::from_str(&line).unwrap()
    }

    fn finish(mut self) {
        drop(self.process.stdin.take());
        let result = self.process.wait().unwrap();
        assert!(result.success(), "Trash client exited: {result}");
    }
}

impl Drop for TrashClient {
    fn drop(&mut self) {
        if self.process.try_wait().unwrap().is_none() {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }
}

fn launch_trash_service(bin: &str, root: &std::path::Path) -> Service {
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("server.log"))
        .unwrap();
    let runtime = root.join("runtime");
    let mut service = Service(Some(
        Command::new(bin)
            .arg("serve")
            .env("HOME", root.join("home"))
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("XDG_DATA_HOME", root.join("data"))
            .env("XDG_STATE_HOME", root.join("state"))
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .unwrap(),
    ));
    let deadline = Instant::now() + Duration::from_secs(3);
    while !runtime.join("lumen-file-operations.sock").exists() && Instant::now() < deadline {
        assert!(
            service.0.as_mut().unwrap().try_wait().unwrap().is_none(),
            "Trash service exited: {}",
            fs::read_to_string(root.join("server.log")).unwrap()
        );
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        runtime.join("lumen-file-operations.sock").exists(),
        "Trash socket absent: {}",
        fs::read_to_string(root.join("server.log")).unwrap()
    );
    service
}

fn create_fixture() -> (std::path::PathBuf, std::path::PathBuf) {
    let root =
        std::path::Path::new("/tmp").join(format!("lumen-trash-client-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    for name in [
        "home",
        "runtime",
        "data",
        "state",
        "data/Trash",
        "data/Trash/files",
        "data/Trash/info",
    ] {
        let path = root.join(name);
        fs::create_dir(&path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let item = root.join("data/Trash/files/Literal # é.txt");
    fs::write(&item, "disposable").unwrap();
    let info = root.join("data/Trash/info/Literal # é.txt.trashinfo");
    fs::write(
        &info,
        format!(
            "[Trash Info]\nPath={}/Literal%20%23%20%C3%A9.txt\n",
            root.join("home").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&info, fs::Permissions::from_mode(0o600)).unwrap();
    (root, item)
}
fn wait_finished(client: &mut TrashClient) {
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let status = client.send(json!({"id":3,"action":"trash-status"}));
        if status["busy"] == false {
            assert_eq!(
                status["operations"].as_array().unwrap().last().unwrap()["state"],
                "complete",
                "{status}"
            );
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Trash operation did not finish: {status}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn confirmed_trash_outlives_client_and_restart_never_replays() {
    let bin = env!("CARGO_BIN_EXE_lumen-file-jobs");
    let (root, item) = create_fixture();
    let metadata = item.metadata().unwrap();
    let mut server = launch_trash_service(bin, &root);
    let mut client = TrashClient::start(bin, &root);
    let prepared = client.send(json!({"id":1,"action":"trash-prepare","mode":"selected","items":[{
        "path":item,"identity":{"device":metadata.dev().to_string(),"inode":metadata.ino().to_string()}
    }]}));
    assert!(prepared.get("error").is_none(), "{prepared}");
    assert_eq!(prepared["count"], 1);
    assert!(item.exists());
    let token = prepared["token"].as_str().unwrap().to_owned();
    let confirmed = client.send(json!({"id":2,"action":"trash-confirm","token":token}));
    assert!(confirmed.get("error").is_none(), "{confirmed}");
    client.finish();
    let mut client = TrashClient::start(bin, &root);
    wait_finished(&mut client);
    assert!(!item.exists());
    client.finish();
    let mut process = server.0.take().unwrap();
    unsafe {
        libc::kill(process.id() as i32, libc::SIGTERM);
    }
    assert!(process.wait().unwrap().success());
    let replacement = root.join("data/Trash/files/Literal # é.txt");
    fs::write(&replacement, "later arrival").unwrap();
    let _restarted = launch_trash_service(bin, &root);
    let mut client = TrashClient::start(bin, &root);
    let replay = client.send(json!({"id":4,"action":"trash-confirm","token":token}));
    assert_eq!(
        replay["operations"].as_array().unwrap().last().unwrap()["state"],
        "complete",
        "{replay}"
    );
    assert_eq!(fs::read_to_string(&replacement).unwrap(), "later arrival");
    let invalid = client
        .send(json!({"id":5,"action":"trash-confirm","token":token,"path":root.join("home")}));
    assert!(invalid.get("error").is_some(), "{invalid}");
    client.finish();
    drop(_restarted);
    let log = fs::read_to_string(root.join("server.log")).unwrap();
    assert!(
        !log.contains("Warning") && !log.contains("Traceback"),
        "{log}"
    );
    fs::remove_dir_all(root).unwrap();
}
