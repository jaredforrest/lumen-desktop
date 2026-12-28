use super::*;
fn serve_status(listener: UnixListener) {
    let (stream, _) = listener.accept().unwrap();
    let mut request = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut request).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&request).unwrap(),
        json!({"action":"trash-status"})
    );
    writeln!(
        reader.get_mut(),
        "{}",
        json!({"available":true,"busy":false})
    )
    .unwrap();
}
#[test]
fn trash_client_preserves_ids_and_forwards_only_typed_requests() {
    let bin = env!("CARGO_BIN_EXE_lumen-file-jobs");
    let runtime = std::path::Path::new("/tmp").join(format!("lumen-tc-{}", std::process::id()));
    fs::create_dir(&runtime).unwrap();
    let socket = runtime.join("lumen-file-operations.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = thread::spawn(move || serve_status(listener));
    let mut child = Command::new(bin)
        .arg("trash-client")
        .env("XDG_RUNTIME_DIR", &runtime)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdin = child.stdin.as_mut().unwrap();
    writeln!(stdin, "{}", json!({"id":1,"action":"job-status"})).unwrap();
    writeln!(
        stdin,
        "{}",
        json!({"id":9_007_199_254_740_992_u64,"action":"trash-status"})
    )
    .unwrap();
    writeln!(stdin, "{}", json!({"id":2,"action":"trash-status"})).unwrap();
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let replies: Vec<Value> = output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect();
    assert_eq!(replies.len(), 3);
    assert_eq!(replies[0]["id"], 1);
    assert!(
        replies[0]["error"]
            .as_str()
            .unwrap()
            .contains("Unsupported")
    );
    assert!(replies[1]["error"].as_str().unwrap().contains("Invalid"));
    assert_eq!(
        replies[2],
        json!({"available":true,"busy":false,"id":2,"action":"trash-status"})
    );
    server.join().unwrap();
    fs::remove_dir_all(runtime).unwrap();
}
