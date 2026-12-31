use super::{Result, Row, Value, dimension, json, record, rect, truthy};
pub fn eligible(row: &Row) -> bool {
    let node = &row.node;
    let state = &node["lumen_state"];
    let relation = &node["lumen_relationships"];
    let pair = &node["lumen_pair"];
    row.floating
        && node["type"] == "floating_con"
        && row
            .workspace
            .as_ref()
            .is_some_and(|ws| ws["name"] != "__i3_scratch")
        && !truthy(&node["fullscreen_mode"])
        && matches!(node["scratchpad_state"].as_str(), None | Some("none"))
        && !truthy(&pair["id"])
        && !truthy(&pair["survivor"])
        && ![
            "filled",
            "zoomed",
            "minimised",
            "hidden",
            "group_hidden",
            "desktop_hidden",
        ]
        .iter()
        .any(|key| truthy(&state[*key]))
        && relation["parent_supported"] == true
        && relation["parent"].is_null()
        && relation["modal"] != true
}

pub fn observed(row: &Row, output: &str) -> Result<Option<Value>> {
    if !eligible(row) {
        return Ok(None);
    }
    let workspace = row
        .workspace
        .as_ref()
        .ok_or("Window workspace unavailable")?;
    let area = rect(&workspace["rect"], "workspace rectangle")?;
    let outer = rect(&row.node["rect"], "container rectangle")?;
    let client = &row.node["window_rect"];
    let deco = row.node["deco_rect"]["height"].as_i64().unwrap_or(0);
    Ok(Some(record(
        &json!({"output":output,"x":outer.x-area.x,"y":outer.y-deco-area.y,
        "width":dimension(&client["width"],1,32768)?,"height":dimension(&client["height"],1,32768)?}),
    )?))
}

pub fn restore_plan(
    row: &Row,
    saved: &Value,
    min_width: i64,
    min_height: i64,
    margin_width: i64,
    margin_height: i64,
) -> Result<Option<Value>> {
    if !eligible(row) {
        return Ok(None);
    }
    let saved = record(saved)?;
    let workspace = row
        .workspace
        .as_ref()
        .ok_or("Window workspace unavailable")?;
    let area = rect(&workspace["rect"], "workspace rectangle")?;
    let outer = rect(&row.node["rect"], "container rectangle")?;
    let client = &row.node["window_rect"];
    let deco = row.node["deco_rect"]["height"].as_i64().unwrap_or(0);
    let pad_width = outer.width - dimension(&client["width"], 1, 32768)?;
    let pad_height = outer.height + deco - dimension(&client["height"], 1, 32768)?;
    if pad_width < 0 || pad_height < 0 {
        return Err("Invalid native geometry padding".into());
    }
    let minimum_width = dimension(&json!(min_width), 1, 32768)?;
    let minimum_height = dimension(&json!(min_height), 1, 32768)?;
    if minimum_width + pad_width > area.width || minimum_height + pad_height > area.height {
        return Ok(None);
    }
    let width = minimum_width.max(
        saved["width"]
            .as_i64()
            .unwrap()
            .min((area.width - margin_width.max(0) - pad_width).max(minimum_width)),
    );
    let height = minimum_height.max(
        saved["height"]
            .as_i64()
            .unwrap()
            .min((area.height - margin_height.max(0) - pad_height).max(minimum_height)),
    );
    let outer_width = width + pad_width;
    let outer_height = height + pad_height;
    let x = area.x
        + (saved["x"]
            .as_i64()
            .unwrap()
            .clamp(0, area.width - outer_width));
    let y = area.y
        + (saved["y"]
            .as_i64()
            .unwrap()
            .clamp(0, area.height - outer_height));
    Ok(Some(
        json!({"width":width,"height":height,"outerWidth":outer_width,"outerHeight":outer_height,"x":x,"y":y}),
    ))
}

pub fn output_for(tree: &Value, workspace_id: i64) -> Option<String> {
    fn walk(node: &Value, workspace_id: i64, output: Option<&str>) -> Option<String> {
        let output = if node["type"] == "output" {
            node["name"].as_str()
        } else {
            output
        };
        if node["type"] == "workspace" && node["id"] == workspace_id {
            return output.map(ToOwned::to_owned);
        }
        for child in ["nodes", "floating_nodes"]
            .into_iter()
            .flat_map(|kind| node[kind].as_array().into_iter().flatten())
        {
            if let Some(found) = walk(child, workspace_id, output) {
                return Some(found);
            }
        }
        None
    }
    walk(tree, workspace_id, None)
}
