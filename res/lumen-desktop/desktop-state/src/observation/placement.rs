use super::{Facts, Result, Value, bool_field, bounds, integer, json, numeric, relationships};

fn check_state(state: &Value, facts: &mut Facts) -> Result<()> {
    if !state.is_null() {
        if !state.is_object() {
            return Err("Invalid placement extension".into());
        }
        for key in ["minimised", "filled"] {
            bool_field(state, key).map_err(|_| "Invalid placement extension")?;
        }
        for key in [
            "zoomed",
            "preferred_zoom",
            "hidden",
            "group_hidden",
            "desktop_hidden",
        ] {
            if !state[key].is_null() && !state[key].is_boolean() {
                return Err("Invalid placement extension".into());
            }
        }
        if state["zoomed"] == true && state["filled"] != true {
            return Err("Zoom state lacks a restore snapshot".into());
        }
        facts.extension = true;
    }
    Ok(())
}
fn paired(pairing: &Value, id: i64, facts: &mut Facts) -> Result<Value> {
    let mut pair = Value::Null;
    if !pairing.is_null() {
        if !pairing.is_object()
            || pairing["version"].as_i64() != Some(1)
            || !pairing["eligible"].is_boolean()
            || !pairing["survivor"].is_boolean()
        {
            return Err("Invalid paired placement extension".into());
        }
        facts.pairs = true;
        if ["id", "partner", "side", "ratio"]
            .iter()
            .any(|key| !pairing[*key].is_null())
        {
            let pair_id = pairing["id"]
                .as_i64()
                .filter(|v| *v > 0 && *v != id)
                .ok_or("Invalid paired member identity or ratio")?;
            let partner = pairing["partner"]
                .as_i64()
                .filter(|v| *v > 0 && *v != id)
                .ok_or("Invalid paired member identity or ratio")?;
            let side = pairing["side"]
                .as_str()
                .filter(|s| matches!(*s, "left" | "right"))
                .ok_or("Invalid paired member identity or ratio")?;
            let ratio = numeric(&pairing["ratio"])
                .filter(|v| *v > 0.0 && *v < 1.0)
                .ok_or("Invalid paired member identity or ratio")?;
            if pairing["survivor"] == true {
                return Err("Invalid paired member identity or ratio".into());
            }
            pair = json!({"id":format!("p-{pair_id}"),"partner":format!("w-{partner}"),"side":side,"ratio":ratio});
        }
    }
    Ok(pair)
}
fn classify(
    pair: &Value,
    fullscreen: i64,
    pairing: &Value,
    state: &Value,
    floating: bool,
) -> &'static str {
    if !pair.is_null() {
        return "paired";
    }
    if fullscreen != 0 || pairing["survivor"] == true {
        "fullscreen"
    } else if state["zoomed"] == true {
        "zoomed"
    } else if state["filled"] == true {
        "filled"
    } else if floating {
        "floating"
    } else {
        "layout_managed"
    }
}
pub(super) fn record(
    node: &Value,
    workspace: &Option<String>,
    output: &Option<String>,
    floating: bool,
    facts: &mut Facts,
) -> Result<()> {
    let properties = &node["window_properties"];
    let id = integer(&node["id"]).ok_or("Invalid or duplicated container identity")?;
    if !facts.seen.insert(id) {
        return Err("Invalid or duplicated container identity".into());
    }
    let state = &node["lumen_state"];
    check_state(state, facts)?;
    let fullscreen = if node["fullscreen_mode"].is_null() {
        0
    } else {
        node["fullscreen_mode"]
            .as_i64()
            .filter(|v| matches!(*v, 0 | 1 | 2))
            .ok_or("Invalid fullscreen state")?
    };

    let pairing = &node["lumen_pair"];
    let pair = paired(pairing, id, facts)?;
    let relation = relationships(&node["lumen_relationships"])?;
    let app = node["app_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| properties["class"].as_str());
    let placement = classify(&pair, fullscreen, pairing, state, floating);
    let border = node["border"].as_str().unwrap_or("");
    let frame = if border == "csd" {
        "client"
    } else if matches!(border, "normal" | "pixel") {
        "compositor"
    } else {
        "unknown"
    };
    facts.windows.push(json!({"id":format!("w-{id}"),"app_hint":app,"identity_assurance":"advertised_unverified",
                "main_window":null,
                "parent":relation.as_ref().and_then(|r|r["parent"].as_i64()).map(|id|format!("w-{id}")),
                    "parent_supported":relation.as_ref().is_some_and(|r|r["parent_supported"]==true),
                    "modal":relation.as_ref().map(|r|r["modal"].clone()).unwrap_or(Value::Null),
                "key":node["focused"]==true,"minimised":if state.is_null(){Value::Null}
                else{state["minimised"].clone()},"group_hidden":state["group_hidden"],"app_hidden":state["hidden"],
                    "desktop_hidden":state["desktop_hidden"],"occluded":null,
                "pair":pair,"paired_fullscreen_survivor":pairing["survivor"],"placement":placement,
                    "space":workspace.as_ref().map(|ws|format!("s-{ws}")),"output":output,
                    "bounds":bounds(&node["rect"])? ,"frame_owner":frame,
                "capabilities":{"document_state":false,"application_menu":false,"app_hide":false,
                    "preferred_zoom":state["preferred_zoom"]==true}}));
    Ok(())
}
