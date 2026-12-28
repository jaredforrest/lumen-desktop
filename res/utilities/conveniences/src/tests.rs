
use super::*;
use serde_json::json;
#[test]
fn geometry_and_options_are_restricted() {
    assert_eq!(
        geometry(&json!({"x":-3,"y":4,"width":128,"height":96})).unwrap(),
        "-3,4 128x96"
    );
    assert!(geometry(&json!({"x":0,"y":0,"width":0,"height":3})).is_err());
    assert!(parse(&["--delay".into(), "31".into()]).is_err());
    assert_eq!(
        parse(&["--mode".into(), "Window".into()])
            .unwrap()
            .mode
            .as_deref(),
        Some("Window")
    );
}
#[test]
fn focused_window_is_found_before_menu_focus() {
    let tree = json!({"nodes":[{"nodes":[{"id":3,"focused":false}],"floating_nodes":[{"id":7,"focused":true}]}]});
    assert_eq!(focused(&tree).unwrap()["id"], 7);
}
#[test]
fn saved_capture_remains_private() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source.png");
    fs::write(&source, b"capture").unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o644)).unwrap();
    let saved = unique_file(root.path(), ".png").unwrap();
    private_copy(&source, &saved).unwrap();
    assert_eq!(
        fs::metadata(&saved).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read(&saved).unwrap(), b"capture");
}
#[test]
fn sway_subscription_reply_is_framed_and_bounded() {
    let (mut writer, mut reader) = UnixStream::pair().unwrap();
    let body = b"{\"success\":true}";
    writer.write_all(b"i3-ipc").unwrap();
    writer
        .write_all(&(body.len() as u32).to_le_bytes())
        .unwrap();
    writer.write_all(&2_u32.to_le_bytes()).unwrap();
    writer.write_all(body).unwrap();
    let (kind, value) = receive(&mut reader).unwrap();
    assert_eq!(kind, 2);
    assert_eq!(value["success"], true);
}
