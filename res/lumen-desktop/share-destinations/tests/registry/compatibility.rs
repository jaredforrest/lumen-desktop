use super::*;
fn legacy(f: &Fixture) -> Provider {
    let mut p = f.provider("first", "ready");
    p.mode = "nearby".into();
    f.config(&p, |c| {
        c["advertisement"] =
            json!("{\"available\":true,\"canSend\":true,\"detail\":\"Choose recipient\"}")
    });
    p
}
#[test]
fn legacy_capability_absence_is_unavailable() {
    let f = Fixture::new();
    let p = legacy(&f);
    let r = f.request(&p);
    f.config(&p, |c| {
        c["advertisement"] = json!("{\"available\":true,\"canSend\":false}")
    });
    assert_eq!(describe(&p).unwrap().state, "unavailable");
    assert_eq!(invoke(&[p], &r).unwrap()["state"], "error");
}
#[test]
fn legacy_handoff_never_executes_send() {
    let f = Fixture::new();
    let p = legacy(&f);
    let r = f.request(&p);
    let result = invoke(std::slice::from_ref(&p), &r).unwrap();
    assert_eq!(result["command"], json!([p.executable, "send", f.file]));
    assert!(!f.request_exists("first"));
}
fn raw_filename(f: &Fixture, p: &Provider) -> Request {
    let mut bytes = f.root.path().as_os_str().as_encoded_bytes().to_vec();
    bytes.extend_from_slice(b"/raw-\xff.txt");
    let raw = PathBuf::from(std::ffi::OsString::from_vec(bytes));
    fs::write(&raw, b"raw unchanged").unwrap();
    let m = raw.metadata().unwrap();
    Request {
        id: p.id.clone(),
        fingerprint: describe(p).unwrap().fingerprint,
        files: vec![File {
            path: RawValue::from_string(format!("\"{}/raw-\\udcff.txt\"", f.root.path().display()))
                .unwrap(),
            device: m.dev().to_string(),
            inode: m.ino().to_string(),
        }],
    }
}
#[test]
fn json_protocol_preserves_non_utf8_filename() {
    let f = Fixture::new();
    let p = f.provider("first", "ready");
    let r = raw_filename(&f, &p);
    assert_eq!(invoke(&[p], &r).unwrap()["state"], "cancelled");
    assert!(
        fs::read_to_string(f.root.path().join("first.request"))
            .unwrap()
            .contains("\\udcff")
    );
}
#[test]
fn legacy_refuses_non_utf8_argv() {
    let f = Fixture::new();
    let p = legacy(&f);
    let r = raw_filename(&f, &p);
    assert!(invoke(&[p], &r).unwrap_err().contains("cannot preserve"));
    assert!(!f.request_exists("first"));
}
