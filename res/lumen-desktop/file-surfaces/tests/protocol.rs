use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

#[test]
fn wip_files_command_preserves_json_line_identity_and_private_preferences() {
    let root = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_lumen-files-rust-wip"))
        .env("XDG_STATE_HOME", root.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let requests = [
        json!({"id":1,"action":"save-preferences","preferences":{"view":"grid","hidden":true}}),
        json!({"id":2,"action":"preferences"}),
    ];
    let mut rows: Vec<Value> = Vec::new();
    {
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        for request in requests {
            writeln!(input, "{request}").unwrap();
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            rows.push(serde_json::from_str(&line).unwrap());
        }
    }
    assert!(child.wait().unwrap().success());
    assert_eq!(rows.len(), 2);
    let saved = rows.iter().find(|row| row["id"] == 1).unwrap();
    let loaded = rows.iter().find(|row| row["id"] == 2).unwrap();
    assert_eq!(saved["action"], "save-preferences");
    assert_eq!(loaded["action"], "preferences");
    assert_eq!(loaded["preferences"]["view"], "grid");
    assert_eq!(loaded["preferences"]["hidden"], true);
    let info = std::fs::metadata(root.path().join("lumen-desktop/session/files.json")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(info.permissions().mode() & 0o077, 0);
}

#[test]
fn oversized_line_is_drained_before_the_next_request() {
    let root = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_lumen-files-rust-wip"))
        .env("XDG_STATE_HOME", root.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    {
        let mut input = child.stdin.take().unwrap();
        writeln!(input, "{}", "x".repeat(70_000)).unwrap();
        writeln!(input, "{}", json!({"id":42,"action":"preferences"})).unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let rows: Vec<Value> = output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["error"], "Invalid request");
    assert_eq!(rows[1]["id"], 42);
}

#[test]
fn local_folder_actions_use_exact_paths_and_do_not_overwrite() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("folder");
    std::fs::create_dir(&folder).unwrap();
    let existing = root.path().join("Existing");
    std::fs::create_dir(&existing).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_lumen-files-rust-wip"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut responses = Vec::new();
    {
        use std::io::{BufRead, BufReader};
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        for request in [
            json!({"id":1,"action":"mkdir","path":folder,"name":"New"}),
            json!({"id":2,"action":"rename","path":folder.join("New"),"name":"Ready"}),
            json!({"id":3,"action":"make-link","path":folder.join("Ready")}),
            json!({"id":4,"action":"rename","path":folder.join("Ready"),"name":"Ready link"}),
        ] {
            writeln!(input, "{request}").unwrap();
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            responses.push(serde_json::from_str::<Value>(&line).unwrap());
        }
    }
    assert!(child.wait().unwrap().success());
    let rows = responses;
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0]["ok"], true);
    assert_eq!(rows[1]["selected"], json!(folder.join("Ready")));
    assert_eq!(rows[2]["selected"], json!(folder.join("Ready link")));
    assert!(rows[3]["error"].as_str().is_some());
    assert!(folder.join("Ready").is_dir());
    assert!(folder.join("Ready link").is_symlink());
    assert!(existing.is_dir());
}

#[test]
fn folder_stack_action_hands_off_only_the_captured_folder() {
    use lumen_file_surfaces::captured::Facts;
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("folder");
    std::fs::create_dir(&folder).unwrap();
    let facts = Facts::read(&folder).unwrap().wire();
    let mut child = Command::new(env!("CARGO_BIN_EXE_lumen-files-rust-wip"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    for (id, expected) in [(1, facts), (2, vec!["0".into(); 6])] {
        writeln!(
            input,
            "{}",
            json!({"id":id,"action":"folder-stack-action","path":folder,"facts":expected})
        )
        .unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        if id == 1 {
            assert_eq!(response["folder"], json!(folder));
            assert_eq!(
                response["expectedFacts"],
                json!(Facts::read(&folder).unwrap().wire())
            );
        } else {
            assert_eq!(response["error"], "The selected file changed");
        }
    }
    drop(input);
    assert!(child.wait().unwrap().success());
}

#[test]
fn listing_watches_its_directory_and_reports_changes() {
    use std::io::{BufRead, BufReader};
    let root = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_lumen-files-rust-wip"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            if let Ok(line) = line {
                let _ = sender.send(serde_json::from_str::<Value>(&line).unwrap());
            }
        }
    });
    writeln!(
        input,
        "{}",
        json!({"id":1,"action":"list","path":root.path()})
    )
    .unwrap();
    let first = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(first["id"], 1);
    assert!(first["error"].is_null(), "{first}");
    std::fs::write(root.path().join("new item"), "content").unwrap();
    let changed = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(changed["event"], "changed", "{changed}");
    assert_eq!(changed["path"], json!(root.path()));
    drop(input);
    assert!(child.wait().unwrap().success());
    reader.join().unwrap();
}
