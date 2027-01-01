use super::{Box4, Result, Row, Value, identity, integer, json, rect, truthy};
fn unsupported(row: &Row) -> bool {
    let node = &row.node;
    let state = &node["lumen_state"];
    let pair = &node["lumen_pair"];
    let relation = &node["lumen_relationships"];
    !row.floating
        || node["type"] != "floating_con"
        || truthy(&node["fullscreen_mode"])
        || !matches!(node["scratchpad_state"].as_str(), None | Some("none"))
        || truthy(&pair["id"])
        || truthy(&pair["survivor"])
        || ["filled", "minimised", "hidden", "desktop_hidden"]
            .iter()
            .any(|key| truthy(&state[*key]))
        || !relation["parent"].is_null()
        || relation["modal"] == true
}
pub(super) fn fit(
    row: &Row,
    (budget_width, budget_height): (i64, i64),
    (min_width, min_height): (i64, i64),
    margins: Option<(i64, i64)>,
) -> Result<(Value, Option<String>)> {
    for (number, name) in [
        (budget_width, "outer width"),
        (budget_height, "outer height"),
        (min_width, "minimum width"),
        (min_height, "minimum height"),
    ] {
        if number < 1 {
            return Err(format!("Invalid {name}"));
        }
    }
    let node = &row.node;
    if unsupported(row) {
        return Ok((
            json!({"changed":false,"supported":false,"reason":"Only visible independent floating windows are fitted"}),
            None,
        ));
    }
    let workspace = row
        .presentation_workspace
        .as_ref()
        .or(row.workspace.as_ref())
        .filter(|workspace| workspace["name"] != "__i3_scratch")
        .ok_or("Window workspace unavailable")?;
    // Native `move position center` still targets structural ownership. Do not
    // resize/recenter against a different presentation area until that native
    // command has an effective-placement contract.
    if row
        .workspace
        .as_ref()
        .is_some_and(|origin| origin["rect"] != workspace["rect"])
    {
        return Ok((
            json!({"changed":false,"supported":false,"reason":"Projected work-area fitting is unavailable"}),
            None,
        ));
    }
    fit_area(
        node,
        workspace,
        (budget_width, budget_height),
        (min_width, min_height),
        margins,
    )
}
fn fit_area(
    node: &Value,
    workspace: &Value,
    (mut budget_width, mut budget_height): (i64, i64),
    (min_width, min_height): (i64, i64),
    margins: Option<(i64, i64)>,
) -> Result<(Value, Option<String>)> {
    let box4 = rect(&node["rect"], "container rectangle")?;
    let client = rect(&node["window_rect"], "client rectangle")?;
    let area = rect(&workspace["rect"], "workspace rectangle")?;
    let deco_height = if node["deco_rect"].is_object() {
        integer(&node["deco_rect"]["height"], "decoration height", 0)?
    } else {
        0
    };
    let pad_width = box4.width - client.width;
    let pad_height = box4.height + deco_height - client.height;
    if pad_width < 0 || pad_height < 0 {
        return Err("Inconsistent native window padding".into());
    }
    if let Some((width, height)) = margins {
        if width < 0 || height < 0 {
            return Err("Invalid workspace margin".into());
        }
        budget_width = (area.width - width).max(1);
        budget_height = (area.height - height).max(1);
    }
    let available_width = budget_width.min(area.width);
    let available_height = budget_height.min(area.height);
    if min_width + pad_width > area.width || min_height + pad_height > area.height {
        return Ok((
            json!({"changed":false,"supported":false,"reason":"Minimum client size exceeds usable workspace"}),
            None,
        ));
    }
    let width = client.width.min(min_width.max(available_width - pad_width));
    let height = client
        .height
        .min(min_height.max(available_height - pad_height));
    placement(
        node,
        Frame {
            box4,
            client,
            area,
            deco_height,
        },
        (width, height),
        (pad_width, pad_height),
        (available_width, available_height),
    )
}
struct Frame {
    box4: Box4,
    client: Box4,
    area: Box4,
    deco_height: i64,
}
fn placement(
    node: &Value,
    frame: Frame,
    (width, height): (i64, i64),
    (pad_width, pad_height): (i64, i64),
    (available_width, available_height): (i64, i64),
) -> Result<(Value, Option<String>)> {
    let Frame {
        box4,
        client,
        area,
        deco_height,
    } = frame;
    let outer_width = width + pad_width;
    let outer_height = height + pad_height;
    let x = box4.x;
    let y = box4.y - deco_height;
    let outside = x < area.x
        || y < area.y
        || x + outer_width > area.x + area.width
        || y + outer_height > area.y + area.height;
    let resized = width != client.width || height != client.height;
    let result = json!({"changed":resized||outside,"supported":true,"clientWidth":width,"clientHeight":height,
            "paddingWidth":pad_width,"paddingHeight":pad_height,"outerWidth":outer_width,"outerHeight":outer_height,
            "budgetWidth":available_width,"budgetHeight":available_height,
            "minimumLimitsMargin":outer_width>available_width||outer_height>available_height,"recentred":outside});
    if !resized && !outside {
        return Ok((result, None));
    }
    let mut commands = Vec::new();
    if resized {
        commands.push(format!(
            "resize set width {outer_width} px height {outer_height} px"
        ));
    }
    if outside {
        commands.push("move position center".into());
    }
    Ok((
        result,
        Some(format!("[{}] {}", identity(node)?, commands.join(", "))),
    ))
}
pub(super) fn preferred(row: &Row, width: i64, height: i64) -> Result<String> {
    if width < 1 || height < 1 || width > 32768 || height > 32768 {
        return Err("Preferred size exceeds supported bounds".into());
    }
    Ok(format!(
        "[{}] lumen_window preferred-size {width} {height}",
        identity(&row.node)?
    ))
}
