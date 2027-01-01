use super::*;
#[test]
fn provider_child() {
    let Ok(role) = std::env::var("SHORTCUT_PROCESS_TEST_ROLE") else {
        return;
    };
    let file = std::env::var("SHORTCUT_PROCESS_TEST_PIDS").unwrap();
    if role == "tree" {
        let descendant = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "process::tests::provider_child"])
            .env("SHORTCUT_PROCESS_TEST_ROLE", "descendant")
            .spawn()
            .unwrap();
        let child = descendant.id();
        fs::write(file, format!("{} {child}", std::process::id())).unwrap();
    }
    if role == "flood" || role == "stderr" {
        use std::io::Write;
        let bytes = [b'x'; 4096];
        loop {
            if role == "stderr" {
                std::io::stderr().write_all(&bytes).unwrap();
            } else {
                std::io::stdout().write_all(&bytes).unwrap();
            }
        }
    }
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}
#[test]
fn bounded_process_cleanup() {
    let root = std::env::temp_dir().join(format!("shortcut-process-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    for role in ["hang", "flood", "stderr", "tree"] {
        let file = root.join(format!("{role}.pids"));
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "process::tests::provider_child", "--nocapture"])
            .env("SHORTCUT_PROCESS_TEST_ROLE", role)
            .env("SHORTCUT_PROCESS_TEST_PIDS", &file);
        let before = Instant::now();
        let result = execute(
            cmd,
            Duration::from_millis(200),
            &root.join("diagnostic.log"),
        );
        assert!(result.is_err());
        assert!(before.elapsed() < Duration::from_secs(3));
        if role == "tree" {
            for pid in fs::read_to_string(file).unwrap().split_whitespace() {
                let pid = pid.parse::<i32>().unwrap();
                assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
                assert_eq!(
                    std::io::Error::last_os_error().raw_os_error(),
                    Some(libc::ESRCH)
                );
            }
        }
    }
    fs::remove_dir_all(root).unwrap();
}
