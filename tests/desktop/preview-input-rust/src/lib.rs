//! Run previews with the same isolated Wayland session as native input tests.
#[path = "../../native-input-rust/src/lib.rs"]
mod native;
pub use native::*;
pub mod keyboard;

use serde_json::Value;
#[path = "../../fixture-support/controls/tree.rs"]
mod tree;

pub fn preview_node(tree: &Value, pid: u32, title: &str) -> Option<Value> {
    tree::find_node(tree, &|item| {
        item["pid"].as_u64() == Some(u64::from(pid))
            && item["name"] == title
            && item["app_id"] == "org.quickshell"
    })
    .cloned()
}

#[test]
fn match_only_the_requested_preview() {
    let target = serde_json::json!({"pid": 3, "name": "Preview", "app_id": "org.quickshell"});
    let tree = serde_json::json!({"nodes": [
        {"pid": 3, "name": "Preview", "app_id": "other"},
        {"pid": 3, "name": "Other", "app_id": "org.quickshell"},
        {"floating_nodes": [target]}
    ]});
    assert_eq!(preview_node(&tree, 3, "Preview"), Some(target));
    assert_eq!(preview_node(&tree, 4, "Preview"), None);
}

#[test]
fn preview_keys() -> Result<()> {
    assert_eq!(keyboard::special("F10"), None);
    assert_eq!(keyboard::special("F11"), Some(87));
    assert_eq!(
        keyboard::text_events("!")?,
        [("m", 1, 0), ("k", 2, 1), ("k", 2, 0), ("m", 0, 0)]
    );
    assert!(keyboard::text_events("é").is_err());
    Ok(())
}
