use super::*;
#[test]
fn captured_destination_requires_exact_native_slot_or_actual_absence() {
    let tree = tree();
    let live = json!({"logicalId":"logical","name":"one","id":4,"output":"HEADLESS-1"});
    assert!(destination(&tree, &live).is_ok());
    let mut absent = live.clone();
    absent["id"] = Value::Null;
    assert!(destination(&tree, &absent).is_err());
    absent["name"] = json!("reserved");
    assert!(destination(&tree, &absent).is_ok());
    let mut wrong = live.clone();
    wrong["id"] = json!(17);
    assert!(destination(&tree, &wrong).is_err());
    wrong["output"] = json!("disconnected");
    assert!(destination(&tree, &wrong).is_err());
}
fn values() -> (Value, Value, Value) {
    (
        json!({"digest":"00".repeat(32),"session":"ab".repeat(16),"generation":"3"}),
        json!({"id":8,"pid":19,"foreign":"surface-a","workspace":4,"output":2,"rect":[3,4,320,240]}),
        json!({"logicalId":"logical-a","workspace":9,"output":2,"name":"two"}),
    )
}
#[test]
fn fixed_wire_is_bounded_and_contains_no_commands() {
    let (n, s, d) = values();
    let wire = packet(&n, &s, &d).unwrap();
    assert_eq!(&wire[..4], b"LST3");
    assert_eq!(
        wire.len(),
        4 + 32 + 16 + 8 + 8 + 4 + 4 + 9 + 8 + 8 + 16 + 8 + 8 + 4 + 3
    );
    assert_eq!(&wire[52..60], &3_u64.to_be_bytes());
    assert!(
        command(&n, &s, &d)
            .unwrap()
            .starts_with("lumen_space_transfer 4c535433")
    );
}
#[test]
fn malformed_unknown_and_oversized_captures_refuse() {
    let (n, s, d) = values();
    for (key, value) in [
        ("id", json!(9_007_199_254_740_992_u64)),
        ("workspace", json!(9_007_199_254_740_992_u64)),
        ("pid", json!(0)),
        ("pid", json!(2147483648_u64)),
        ("foreign", json!("x".repeat(257))),
        ("rect", json!([0, 0, 0, 4])),
        ("extra", json!(true)),
    ] {
        let mut bad = s.clone();
        bad[key] = value;
        assert!(packet(&n, &bad, &d).is_err(), "{bad}");
    }
    for value in [json!("bad\nname"), json!("x".repeat(513)), json!(null)] {
        let mut bad = d.clone();
        bad["name"] = value;
        assert!(packet(&n, &s, &bad).is_err());
    }
    let mut bad = n.clone();
    bad["digest"] = json!("XX".repeat(32));
    assert!(packet(&bad, &s, &d).is_err());
}
#[test]
fn absent_destination_has_explicit_zero_identity() {
    let (n, s, mut d) = values();
    d["workspace"] = Value::Null;
    assert!(packet(&n, &s, &d).is_ok());
    d["workspace"] = json!(0);
    assert!(packet(&n, &s, &d).is_err());
}
