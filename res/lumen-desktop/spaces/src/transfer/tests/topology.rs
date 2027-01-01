use super::*;
#[test]
fn normalized_native_golden_and_malformed_identity_refusal() {
    let tree: Value = serde_json::from_str(r#"{"id":1,"type":"root","nodes":[
        {"id":4,"type":"workspace","focus":[9,8],"nodes":[{"id":10},{"id":11}],
         "floating_nodes":[{"id":9,"focused":false},{"id":8,"focused":true}]}]}"#).unwrap();
    let original = tree.clone();
    assert_eq!(
        format!("{:x}", Sha256::digest(topology(&tree).unwrap())),
        "861cab3b9443f4463db768e0e01dbe76425534531e1910500191634187f80850"
    );
    assert_eq!(
        tree, original,
        "Normalization must not mutate the caller's captured native tree"
    );
    let mut changed = tree.clone();
    changed["nodes"][0]["nodes"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_ne!(
        topology(&tree).unwrap(),
        topology(&changed).unwrap(),
        "Tiling order remains bound"
    );
    for replacement in [
        json!({}),
        json!({"id":8}),
        json!({"id":10}),
        json!({"id":1.0}),
        json!({"id":9_007_199_254_740_992_u64}),
    ] {
        let mut bad = tree.clone();
        bad["nodes"][0]["floating_nodes"][0] = replacement;
        assert!(topology(&bad).is_err());
    }
    changed = tree.clone();
    changed["nodes"][0]["floating_nodes"][0]["focused"] = json!(true);
    assert_ne!(topology(&tree).unwrap(), topology(&changed).unwrap());
}
#[test]
fn harmless_floating_raise_is_distinct_from_focus_or_structural_change() {
    let mut a = tree();
    let workspace = &mut a["nodes"][0]["nodes"][0];
    let first = workspace["nodes"][0].clone();
    let mut second = first.clone();
    second["id"] = json!(9);
    second["foreign_toplevel_identifier"] = json!("surface-b");
    workspace["floating_nodes"] = json!([second, first]);
    workspace["nodes"] = json!([]);
    workspace["focus"] = json!([9, 8]);
    let mut b = a.clone();
    b["nodes"][0]["nodes"][0]["floating_nodes"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_ne!(
        guard::canonical_topology(&a).unwrap(),
        guard::canonical_topology(&b).unwrap(),
        "Existing focus guard must keep strict floating order"
    );
    assert_eq!(
        snapshot(&a).unwrap(),
        snapshot(&b).unwrap(),
        "Raising the already-focused Overview must not retire an otherwise identical transfer"
    );
    b["nodes"][0]["nodes"][0]["focus"] = json!([8, 9]);
    assert_ne!(snapshot(&a).unwrap(), snapshot(&b).unwrap());
}
#[test]
fn native_frame_projection_golden_accepts_zero_and_overwrites_reserved_field() {
    let raw = json!({"id":1,"type":"con","pid":19,"rect":{"x":3,"y":4,"width":0,"height":0},
            "lumen_transfer_frame":"untrusted"});
    let digest = format!("{:x}", Sha256::digest(topology(&raw).unwrap()));
    assert_eq!(
        digest,
        "d827ac360164dfb9c15fb63c81809e6448f38e7428b2d120f33e622667f25e1e"
    );
    let mut clean = raw.clone();
    clean
        .as_object_mut()
        .unwrap()
        .remove("lumen_transfer_frame");
    assert_eq!(topology(&raw).unwrap(), topology(&clean).unwrap());
    clean["rect"]["x"] = json!(4);
    assert_ne!(topology(&raw).unwrap(), topology(&clean).unwrap());
    clean["rect"]["width"] = json!(-1);
    assert!(topology(&clean).is_err());
}
