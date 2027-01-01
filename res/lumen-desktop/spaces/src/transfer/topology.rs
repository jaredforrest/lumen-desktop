use super::{Result, Value, guard, id, json};
pub(super) fn topology(tree: &Value) -> Result<Vec<u8>> {
    // Validate the complete raw input before cloning. Only native floating
    // stacking order is irrelevant to an exact captured transfer; focus order,
    // tiling order and all other facts retain the shared codec's semantics.
    guard::canonical_topology(tree)?;
    fn normalize(
        node: &mut Value,
        depth: usize,
        ids: &mut std::collections::HashSet<u64>,
    ) -> Result<()> {
        if depth > 64 || !node.is_object() || ids.len() >= 8192 || !ids.insert(id(&node["id"])?) {
            return Err("Invalid or duplicate native transfer topology identity".into());
        }
        frame(node)?;
        for key in ["nodes", "floating_nodes"] {
            if let Some(value) = node.get_mut(key) {
                let children = value
                    .as_array_mut()
                    .ok_or("Invalid native transfer child list")?;
                if children.len() > 8192 {
                    return Err("Native transfer child limit".into());
                }
                for child in children.iter_mut() {
                    normalize(child, depth + 1, ids)?;
                }
                if key == "floating_nodes" {
                    children.sort_by_key(|child| child["id"].as_u64());
                }
            }
        }
        Ok(())
    }
    let mut normalized = tree.clone();
    normalize(&mut normalized, 0, &mut std::collections::HashSet::new())?;
    guard::canonical_topology(&normalized)
}
fn frame(node: &mut Value) -> Result<()> {
    node.as_object_mut()
        .ok_or("Invalid native transfer node")?
        .remove("lumen_transfer_frame");
    if node["pid"].as_i64().is_some_and(|pid| pid > 0) {
        let mut frame = Vec::new();
        for (index, key) in ["x", "y", "width", "height"].into_iter().enumerate() {
            let value = node["rect"][key]
                .as_i64()
                .filter(|value| i32::try_from(*value).is_ok() && (index < 2 || *value >= 0))
                .ok_or("Invalid native transfer frame")?;
            frame.push(json!(value));
        }
        node["lumen_transfer_frame"] = json!(frame);
    }
    Ok(())
}
