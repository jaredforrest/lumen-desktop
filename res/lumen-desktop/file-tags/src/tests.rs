use super::{inspection::link_error, metadata::decode};
use super::*;

#[test]
fn metadata_rejects_invalid_tags_and_versions() {
    assert_eq!(
        decode(br#"{"version":1,"tags":["red","blue"]}"#).unwrap(),
        ["red", "blue"]
    );
    for raw in [
        br#"{"version":true,"tags":["red"]}"#.as_slice(),
        br#"{"version":2,"tags":["red"]}"#,
        br#"{"version":1,"tags":["red","red"]}"#,
        br#"{"version":1,"tags":["cyan"]}"#,
        br#"not json"#,
    ] {
        assert!(decode(raw).is_err());
    }
}

#[test]
fn exact_identity_rejects_imprecise_numbers() {
    assert_eq!(component(&json!("18446744073709551615")).unwrap(), u64::MAX);
    assert_eq!(
        component(&json!(9_007_199_254_740_991_u64)).unwrap(),
        9_007_199_254_740_991
    );
    for value in [
        json!(true),
        json!(-1),
        json!(9_007_199_254_740_992_u64),
        json!("01"),
        json!("18446744073709551616"),
        json!(1.0),
    ] {
        assert!(component(&value).is_err(), "{value}");
    }
    assert!(expected_identity(&json!({"device":"1","inode":"2","extra":0})).is_err());
}

#[test]
fn index_uses_canonical_order() {
    let raw = br#"{"version":1,"tags":["blue","red"]}"#;
    let tags = projection(Ok(Some(raw.to_vec())));
    assert_eq!(tags["tags"][0]["id"], "red");
    assert_eq!(tags["tags"][1]["id"], "blue");
}

#[test]
fn link_failures_have_stable_user_states() {
    assert_eq!(link_error(libc::ENOENT).0, "broken");
    assert_eq!(link_error(libc::ENOTDIR).0, "broken");
    assert_eq!(link_error(libc::ELOOP).0, "chain-limit");
    assert_eq!(link_error(libc::EACCES).0, "permission-denied");
    assert_eq!(link_error(libc::EPERM).0, "permission-denied");
    assert_eq!(link_error(libc::EIO).0, "unavailable");
}
