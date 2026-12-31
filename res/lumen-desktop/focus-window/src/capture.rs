use super::{Result, Value, native_nodes};
fn foreign(value: &Value) -> Result<&str> {
    let id = value.as_str().ok_or("Native window identity unavailable")?;
    if id.len() != 32
        || !id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("Invalid native window identity".into());
    }
    Ok(id)
}
pub(super) fn capture_window(tree: &Value, app: &str, title: &str) -> Result<Value> {
    if app.is_empty() || app.len() > 4096 || title.len() > 4096 {
        return Err("Bounded native window labels required".into());
    }
    let mut nodes = Vec::new();
    native_nodes(tree, &mut nodes, 0)?;
    let matches = nodes
        .into_iter()
        .filter(|n| {
            n["app_id"] == app && n["name"] == title && n["pid"].as_u64().is_some_and(|p| p > 0)
        })
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Err("The window identity is missing or ambiguous".into());
    }
    let node = matches[0];
    let id = node["id"]
        .as_u64()
        .filter(|id| *id > 0 && *id <= 9_007_199_254_740_991)
        .ok_or("Invalid native container")?;
    let pid = node["pid"]
        .as_u64()
        .filter(|pid| *pid <= u32::MAX.into())
        .ok_or("Invalid native PID")?;
    let foreign = foreign(&node["foreign_toplevel_identifier"])?;
    Ok(
        serde_json::json!({"version":1,"conId":id,"pid":pid,"foreignId":foreign,"appId":app,"title":title,
                "key":format!("{id}:{pid}:{foreign}")}),
    )
}
pub(super) fn capture_identity(capture: &Value) -> Result<(u64, u64, &str, &str)> {
    if capture["version"] != 1 {
        return Err("Unsupported window capture".into());
    }
    let id = capture["conId"]
        .as_u64()
        .filter(|id| *id > 0 && *id <= 9_007_199_254_740_991)
        .ok_or("Invalid captured container")?;
    let pid = capture["pid"]
        .as_u64()
        .filter(|pid| *pid > 0 && *pid <= u32::MAX.into())
        .ok_or("Invalid captured PID")?;
    let foreign = foreign(&capture["foreignId"])?;
    let app = capture["appId"]
        .as_str()
        .filter(|app| !app.is_empty() && app.len() <= 4096)
        .ok_or("Invalid captured application")?;
    if !capture["title"]
        .as_str()
        .is_some_and(|title| title.len() <= 4096)
    {
        return Err("Invalid captured title".into());
    }
    if capture["key"] != format!("{id}:{pid}:{foreign}") {
        return Err("Window capture key mismatch".into());
    }
    Ok((id, pid, foreign, app))
}
pub(super) fn captured_node<'a>(tree: &'a Value, capture: &Value) -> Result<&'a Value> {
    let (id, pid, foreign, app) = capture_identity(capture)?;
    let mut nodes = Vec::new();
    native_nodes(tree, &mut nodes, 0)?;
    nodes
        .into_iter()
        .find(|node| {
            node["id"] == id
                && node["pid"] == pid
                && node["foreign_toplevel_identifier"] == foreign
                && node["app_id"] == app
        })
        .ok_or("The captured window is no longer available".into())
}
pub(super) fn captured_action(capture: &Value, action: &str) -> Result<String> {
    let (id, _, _, _) = capture_identity(capture)?;
    if ![
        "close",
        "minimize",
        "fullscreen",
        "fill",
        "left",
        "right",
        "top",
        "bottom",
        "top-left",
        "top-right",
        "bottom-left",
        "bottom-right",
        "restore",
    ]
    .contains(&action)
    {
        return Err("Unsupported captured window action".into());
    }
    Ok(format!("[con_id={id}] lumen_window {action}"))
}
pub(super) fn layout_hover(node: &Value, capture: &Value, x: f64, y: f64) -> Result<Value> {
    let (id, _, _, _) = capture_identity(capture)?;
    if !x.is_finite() || !y.is_finite() || x.abs() > 100_000.0 || y.abs() > 100_000.0 {
        return Err("Invalid hover anchor".into());
    }
    let coordinate = |axis: &str| -> Result<f64> {
        Ok(node["rect"][axis]
            .as_f64()
            .ok_or("Missing native frame coordinate")?
            + node["window_rect"][axis]
                .as_f64()
                .ok_or("Missing native client coordinate")?)
    };
    Ok(
        serde_json::json!({"lumen_layout":1,"id":id,"x":coordinate("x")?+x,"y":coordinate("y")?+y,"capture":capture}),
    )
}
