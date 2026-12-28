use super::*;

#[test]
fn local_uri_accepts_only_local_absolute_resources() {
    assert_eq!(
        local_uri("file:///tmp/a%20b").unwrap(),
        PathBuf::from("/tmp/a b")
    );
    for invalid in [
        "https://host/file",
        "file://host/path",
        "file:///tmp/%ZZ",
        "file:///tmp/%00",
    ] {
        assert!(local_uri(invalid).is_err());
    }
}
