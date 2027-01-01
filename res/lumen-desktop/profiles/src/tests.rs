use super::{Bridge, atomic, load, merge, partition};
use serde_json::json;
use std::fs;

#[test]
fn nested_fields_separate_from_preference_policy() {
    let policy = json!({"editing":{"markup":{"trackFormatting":true}}});
    let fields = json!({"editing":{"markup":{"comments":true,"ink":true}}});
    let value = json!({"editing":{"markup":{"trackFormatting":true,"comments":false,"ink":true}}});
    let (preference, state) = partition(&value, &policy, &fields, "").unwrap();
    assert_eq!(preference, policy);
    assert_eq!(
        state,
        json!({"editing":{"markup":{"comments":false,"ink":true}}})
    );
    assert_eq!(merge(&[&state, &policy]).unwrap(), value);
    assert!(partition(&preference, &json!({}), &fields, "").is_err());
}

#[test]
fn prepare_and_collect_keep_unclassified_fields_private() {
    let root = std::env::temp_dir().join(format!("native-profile-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let bridge = Bridge::new(
        "fixture",
        json!({"ui.json":{"theme":"light"}}),
        json!({"ui.json":{"recent":[]}}),
        super::projection::Roots {
            profile: root.join("profile"),
            state: root.join("state"),
            cache: root.join("cache"),
        },
        json!({}),
    );
    atomic(
        &bridge.profile.join("ui.json"),
        &json!({"theme":"light","recent":["my.docx"]}),
    )
    .unwrap();
    bridge.prepare().unwrap();
    assert_eq!(
        load(&bridge.state.join("ui.json")).unwrap(),
        json!({"recent":["my.docx"]})
    );
    assert!(bridge.profile.join("ui.json").is_symlink());
    atomic(
        &bridge.cache.join("ui.json"),
        &json!({"theme":"dark","recent":["new.docx"]}),
    )
    .unwrap();
    assert_eq!(
        bridge.collect().unwrap(),
        json!({"ui.json":{"theme":"dark"}})
    );
    atomic(
        &bridge.cache.join("ui.json"),
        &json!({"theme":"dark","recent":["new.docx"],"token":"private"}),
    )
    .unwrap();
    assert!(bridge.collect().is_err());
    let draft = load(&bridge.state.join("unclassified-profile-draft.json")).unwrap();
    assert_eq!(draft["native"]["token"], "private");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn prism_credentials_remain_state_and_detection_is_cache() {
    let root = std::env::temp_dir().join(format!("native-prism-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let bridge = Bridge::new(
        "prism",
        json!({"prismlauncher.cfg":{"ApplicationTheme":"system","MaxMemAlloc":"8192"}}),
        json!({"prismlauncher.cfg":{"ProxyPass":"","SelectedInstance":""}}),
        super::projection::Roots {
            profile: root.join("profile"),
            state: root.join("state"),
            cache: root.join("cache"),
        },
        json!({"prismlauncher.cfg":{"JavaSignature":""}}),
    );
    bridge
        .write_native(
            &bridge.profile.join("prismlauncher.cfg"),
            &json!({
                "ApplicationTheme":"system","MaxMemAlloc":"8192","ProxyPass":"private-fixture",
                "SelectedInstance":"My game","JavaSignature":"probe-result"
            }),
        )
        .unwrap();
    bridge.prepare().unwrap();
    assert_eq!(
        load(&bridge.state.join("prismlauncher.cfg")).unwrap(),
        json!({"ProxyPass":"private-fixture","SelectedInstance":"My game"})
    );
    assert_eq!(
        load(&bridge.cache.join("prismlauncher.cfg.derived")).unwrap()["JavaSignature"],
        "probe-result"
    );
    fs::remove_file(bridge.cache.join("prismlauncher.cfg")).unwrap();
    fs::remove_file(bridge.cache.join("prismlauncher.cfg.derived")).unwrap();
    bridge.prepare().unwrap();
    let restored = bridge
        .read_native(&bridge.cache.join("prismlauncher.cfg"))
        .unwrap();
    assert_eq!(restored["ProxyPass"], "private-fixture");
    assert_eq!(restored["JavaSignature"], "");
    bridge
        .write_native(
            &bridge.cache.join("prismlauncher.cfg"),
            &json!({
                "ApplicationTheme":"dark","MaxMemAlloc":"8192","ProxyPass":"updated-private",
                "SelectedInstance":"My game","JavaSignature":"","NewField":"unclassified"
            }),
        )
        .unwrap();
    assert!(bridge.collect().is_err());
    assert_eq!(
        load(&bridge.state.join("unclassified-profile-draft.json")).unwrap()["native"]["NewField"],
        "unclassified"
    );
    assert_eq!(
        load(&bridge.state.join("prismlauncher.cfg")).unwrap()["ProxyPass"],
        "updated-private"
    );
    fs::remove_dir_all(root).unwrap();
}
