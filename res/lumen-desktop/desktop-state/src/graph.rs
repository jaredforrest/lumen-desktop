use super::{HashMap, HashSet, Result, Value, json, relationships};
pub fn contexts(windows: &[Value], main_by_app: Option<&Value>) -> Result<Value> {
    let mut by_id = HashMap::new();
    for window in windows {
        let id = &window["id"];
        if !(id.is_string() || id.as_i64().is_some()) {
            return Err("Invalid window identity in context graph".into());
        }
        let key = id.to_string();
        if by_id.insert(key, window).is_some() {
            return Err("Duplicate window in context graph".into());
        }
    }
    let mut result = serde_json::Map::new();
    for window in windows {
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        let mut current = Some(window);
        while let Some(item) = current {
            let key = item["id"].to_string();
            if !seen.insert(key) {
                return Err("Cyclic native parent graph".into());
            }
            chain.push(item);
            current = if item["parent"].is_null() {
                None
            } else {
                by_id.get(&item["parent"].to_string()).copied()
            };
        }
        let app = chain.iter().rev().find_map(|item| {
            item["app_hint"]
                .as_str()
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
        });
        let parent =
            if window["parent"].is_null() || !by_id.contains_key(&window["parent"].to_string()) {
                Value::Null
            } else {
                window["parent"].clone()
            };
        let context = chain.last().ok_or("Invalid context graph")?["id"].clone();
        let key = window["id"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| window["id"].to_string());
        result.insert(key,json!({"application_hint":app,"context_window":context,"parent":parent,"main_window":null,
                    "main_source":"unavailable"}));
    }

    declare_mains(&mut result, &by_id, main_by_app)?;
    Ok(Value::Object(result))
}
fn declare_mains(
    result: &mut serde_json::Map<String, Value>,
    by_id: &HashMap<String, &Value>,
    main_by_app: Option<&Value>,
) -> Result<()> {
    if let Some(declarations) = main_by_app.and_then(Value::as_object) {
        for (app, main) in declarations {
            if app.is_empty()
                || !(main.is_string() || main.as_i64().is_some())
                || !by_id.contains_key(&main.to_string())
            {
                return Err("Adapter main window is unavailable".into());
            }
            let key = main
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| main.to_string());
            if result[&key]["application_hint"] != app.as_str() {
                return Err("Adapter main window belongs to another application context".into());
            }
            for item in result.values_mut() {
                if item["application_hint"] == app.as_str() {
                    item["main_window"] = main.clone();
                    item["main_source"] = json!("application_adapter");
                }
            }
        }
    }
    Ok(())
}
pub fn activation_target(windows: &[Value], target: &Value) -> Result<Value> {
    let mut target = target.clone();
    let mut seen = HashSet::new();
    loop {
        if !windows.iter().any(|window| window["id"] == target) {
            return Err("Activation target is unavailable".into());
        }
        if !seen.insert(target.to_string()) {
            return Err("Cyclic modal parent graph".into());
        }
        let children = windows
            .iter()
            .filter(|window| window["parent"] == target && window["modal"] == true)
            .collect::<Vec<_>>();
        if children.len() > 1 {
            return Err("Ambiguous modal descendants".into());
        }
        let Some(child) = children.first() else {
            return Ok(target);
        };
        target = child["id"].clone();
    }
}
pub fn tree_context(tree: &Value) -> Result<Value> {
    fn walk(node: &Value, windows: &mut Vec<Value>) -> Result<()> {
        if !node["app_id"].is_null() || !node["window"].is_null() {
            let relation = relationships(&node["lumen_relationships"])?;
            let app = node["app_id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| node["window_properties"]["class"].as_str());
            windows.push(json!({"id":node["id"],"app_hint":app,
                        "parent":relation.as_ref().map(|r|r["parent"].clone()).unwrap_or(Value::Null),
                        "modal":relation.as_ref().map(|r|r["modal"].clone()).unwrap_or(Value::Null)}));
        }
        for key in ["nodes", "floating_nodes"] {
            if let Some(children) = node[key].as_array() {
                for child in children {
                    walk(child, windows)?;
                }
            }
        }
        Ok(())
    }
    let mut windows = Vec::new();
    walk(tree, &mut windows)?;
    contexts(&windows, None)
}
