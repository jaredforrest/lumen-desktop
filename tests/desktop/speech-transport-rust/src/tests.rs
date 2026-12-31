use super::*;
#[test]
fn accepted_speech_requires_queue_ack_and_keeps_lifecycle() {
    let protocol = " 24:DATA:|SET self CLIENT_NAME unknown:Orca:default\n| (1)\n 24:DATA:|SPEAK\n| (1)\n \
        24:DATA:|Sentinel Alpha\n| (1)\n 24:DATA:|.\n| (1)\n 24:REPLY:|225-7\n225 OK MESSAGE QUEUED\n|\n \
        24:REPLY:|701-7\n701-1\n701 BEGIN\n|\n 24:REPLY:|702-7\n702-1\n702 END\n|\n";
    let rows = transport_messages(protocol).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["client"], "unknown:Orca:default");
    assert_eq!(rows[0]["text"], "Sentinel Alpha");
    assert_eq!(rows[0]["events"], json!(["BEGIN", "END"]));
    assert!(
        transport_messages(&protocol[..protocol.find(" 24:REPLY:").unwrap()])
            .unwrap()
            .is_empty()
    );
}
#[test]
fn spoken_words_survive_ssml_and_debug_extraction() {
    assert_eq!(
        plain_text("<speak>Sentinel <mark name=\"1\"/>Alpha</speak>"),
        "Sentinel Alpha"
    );
    assert_eq!(plain_text("<speak>One &amp; Two</speak>"), "One & Two");
    assert_eq!(
        utterances("x SPEECH OUTPUT: 'Alpha' voice\nx SPEECH OUTPUT: 'Beta' voice").unwrap(),
        ["'Alpha' voice", "'Beta' voice"]
    );
}
#[test]
fn retirement_keeps_logs_and_symlink_target() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("retained");
    fs::write(&target, "retained").unwrap();
    fs::create_dir(root.path().join("speech-modules")).unwrap();
    symlink(&target, root.path().join("speech-modules/sd_generic")).unwrap();
    let socket = std::os::unix::net::UnixListener::bind(root.path().join("speech.sock")).unwrap();
    retire(root.path()).unwrap();
    assert!(!root.path().join("speech.sock").exists());
    assert!(!root.path().join("speech-modules/sd_generic").is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), "retained");
    drop(socket);
}
#[test]
fn startup_failure_reports_actual_child_exit() {
    let root = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("LUMEN_TRUE")).spawn().unwrap();
    let error = wait_for_socket(&root.path().join("absent.sock"), &mut child).unwrap_err();
    assert!(error.to_string().contains("exit status: 0"));
    assert!(child.try_wait().unwrap().is_some());
}
#[test]
fn retirement_requires_exact_private_runtime_identity() {
    let root = tempfile::tempdir().unwrap();
    let runtime = tempfile::Builder::new()
        .prefix("lumen-speech-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in("/tmp")
        .unwrap();
    let info = fs::symlink_metadata(runtime.path()).unwrap();
    fs::write(
        root.path().join("speech-runtime.json"),
        serde_json::to_vec(&json!({
            "path": runtime.path(), "device": info.dev(), "inode": info.ino() + 1, "uid": info.uid()
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(
        retire(root.path())
            .unwrap_err()
            .to_string()
            .contains("identity changed")
    );
    assert!(runtime.path().is_dir());
    fs::write(
        root.path().join("speech-runtime.json"),
        serde_json::to_vec(&json!({
            "path": runtime.path(), "device": info.dev(), "inode": info.ino(), "uid": info.uid()
        }))
        .unwrap(),
    )
    .unwrap();
    let _socket =
        std::os::unix::net::UnixListener::bind(runtime.path().join("speech.sock")).unwrap();
    fs::write(root.path().join("retained.log"), "diagnostic").unwrap();
    retire(root.path()).unwrap();
    assert!(!runtime.path().exists());
    assert_eq!(
        fs::read_to_string(root.path().join("retained.log")).unwrap(),
        "diagnostic"
    );
}
#[test]
fn lease_drop_retains_actual_replacement_directory() {
    let runtime = tempfile::Builder::new()
        .prefix("lumen-speech-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in("/tmp")
        .unwrap();
    let path = runtime.path().to_owned();
    let displaced = path.with_extension("displaced");
    let lease = RuntimeLease::adopt(runtime).unwrap();
    fs::rename(&path, &displaced).unwrap();
    fs::create_dir(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(path.join("retained"), "replacement survives guard refusal").unwrap();
    assert!(retire_runtime(&lease.identity).is_err());
    drop(lease);
    assert_eq!(
        fs::read_to_string(path.join("retained")).unwrap(),
        "replacement survives guard refusal"
    );
    assert!(displaced.is_dir());
    fs::remove_file(path.join("retained")).unwrap();
    fs::remove_dir(&path).unwrap();
    fs::remove_dir(&displaced).unwrap();
}
#[test]
fn early_failure_drops_reap_owned_child_then_retire_runtime() {
    let runtime = tempfile::Builder::new()
        .prefix("lumen-speech-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in("/tmp")
        .unwrap();
    let path = runtime.path().to_owned();
    let mut child_id = 0;
    let result: Result<()> = (|| {
        let _lease = RuntimeLease::adopt(runtime)?;
        let child = OwnedChild(
            Command::new(Path::new(env!("LUMEN_TRUE")).with_file_name("sleep"))
                .arg("60")
                .spawn()?,
        );
        child_id = child.id();
        fs::write(
            path.join("missing-parent/dispatcher-process.json"),
            "diagnostic",
        )?;
        Ok(())
    })();
    assert!(result.is_err());
    assert!(child_id > 0);
    assert!(!path.exists());
    let mut status = 0;
    assert_eq!(
        unsafe { libc::waitpid(child_id as i32, &mut status, libc::WNOHANG) },
        -1
    );
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ECHILD)
    );
}
