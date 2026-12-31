use super::*;
use serde_json::json;
#[test]
fn native_double_spelling_keeps_exact_canonical_bits() {
    // Exact C/json-c native output fraction, independently hashed by the
    // unchanged upstream C canonical encoder and SHA256 implementation.
    let tree: Value = serde_json::from_str(r#"{"percent":0.45454545454545453}"#).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(canonical_topology(&tree).unwrap())),
        "60ffe22922859c42204319180bea585e68227bb31dee3c816a16e8302f0f329a"
    );
}
#[test]
fn canonical_golden_and_projection_bounds() {
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(canonical_topology(&json!({})).unwrap())
        ),
        "b45482224b439a3d548c65378929b7dcc16a42288530b7b20d5c8103cc879d10"
    );
    let mut bytes = Vec::new();
    canonical(&json!({"z":true,"a":[null,-2,"x",1.5]}), &mut bytes, 0).unwrap();
    assert_eq!(
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        "060000000204000000016105000000040002fffffffffffffffe040000000178033ff800000000000004000000017a0101"
    );
    let a = json!({"id":1,"type":"con","name":"one","representation":"one","rect":{"x":1},
            "lumen_state":{"hidden":false}});
    let mut b = a.clone();
    b["name"] = json!("two");
    b["rect"]["x"] = json!(9);
    b["representation"] = json!("two");
    assert_eq!(
        canonical_topology(&a).unwrap(),
        canonical_topology(&b).unwrap()
    );
    b["lumen_state"]["hidden"] = json!(true);
    assert_ne!(
        canonical_topology(&a).unwrap(),
        canonical_topology(&b).unwrap()
    );
    let mut deep = Value::Null;
    for _ in 0..66 {
        deep = json!([deep]);
    }
    assert!(canonical_topology(&deep).is_err());
    assert!(
        canonical_topology(&json!({"app_id":"x","payload":"x".repeat(MAX_TOPOLOGY_BYTES)}))
            .is_err()
    );
    assert!(canonical_topology(&json!({"id":u64::MAX})).is_err());
}
#[test]
fn presentation_mode_and_revision_invalidate_captured_topology() {
    let before = json!({"window_groups":{"enabled":true,"revision":12,"window_mode":"all_together","groups":[]}});
    let mut mode = before.clone();
    mode["window_groups"]["window_mode"] = json!("one_at_a_time");
    assert_ne!(
        canonical_topology(&before).unwrap(),
        canonical_topology(&mode).unwrap()
    );
    let mut revision = before.clone();
    revision["window_groups"]["revision"] = json!(13);
    assert_ne!(
        canonical_topology(&before).unwrap(),
        canonical_topology(&revision).unwrap()
    );
}
#[test]
fn writer_refuses_unknown_duplicate_and_out_of_order_actions() {
    let target = json!({"id":1,"pid":10,"foreign_toplevel_identifier":"surface","app_id":"x"});
    let tree = json!({"nodes":[target]});
    let source = json!({"kind":"none"});
    for actions in [
        json!([{"op":"shell","conId":1}]),
        json!([{"op":"unhide","conId":1},{"op":"unhide","conId":1}]),
        json!([{"op":"focus","conId":1},{"op":"show","conId":1}]),
        json!([{"op":"show","conId":1}]),
    ] {
        assert!(packet(&tree, &source, &target, actions.as_array().unwrap()).is_err());
    }
    assert!(packet(&tree, &json!({"kind":"unsupported"}), &target, &[]).is_err());
    assert!(
        packet(
            &tree,
            &source,
            &target,
            &vec![json!({"op":"unhide","conId":1}); MAX_ACTIONS + 1]
        )
        .is_err()
    );
    assert!(command(&vec![0; MAX_BYTES + 1]).is_err());
}
