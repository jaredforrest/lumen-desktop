use super::{Result, Value, bool_field, bounds, integer, json, numeric, relationships, HashSet, HashMap, contexts};

mod placement;
struct Facts {
    windows: Vec<Value>,
    spaces: Vec<Value>,
    seen: HashSet<i64>,
    seen_spaces: HashSet<i64>,
    extension: bool,
    pairs: bool,
}
fn walk(
    node: &Value,
    workspace: Option<String>,
    output: Option<String>,
    floating: bool,
    facts: &mut Facts,
) -> Result<()> {
    validate_node(node)?;
    let mut workspace = workspace;
    let mut output = output;
    if node["type"] == "output" {
        let name = node["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("Invalid output identity")?;
        output = Some(name.into());
    }
    if node["type"] == "workspace" {
        workspace = Some(workspace_id(node, &output, facts)?);
    }
    if !node["app_id"].is_null() || !node["window"].is_null() {
        placement::record(node, &workspace, &output, floating, facts)?;
    }
    if let Some(children) = node["nodes"].as_array() {
        for child in children {
            walk(child, workspace.clone(), output.clone(), floating, facts)?;
        }
    }
    if let Some(children) = node["floating_nodes"].as_array() {
        for child in children {
            walk(child, workspace.clone(), output.clone(), true, facts)?;
        }
    }
    Ok(())
}

fn validate_node(node: &Value) -> Result<()> {
    if !node.is_object() {
        return Err("Invalid compositor node".into());
    }
    for key in ["nodes", "floating_nodes"] {
        if !node[key].is_null() && !node[key].is_array() {
            return Err("Invalid node children".into());
        }
    }
    if !node["focused"].is_null() && !node["focused"].is_boolean() {
        return Err("Invalid focus state".into());
    }
    if !node["app_id"].is_null() && !node["app_id"].is_string() {
        return Err("Invalid application hint".into());
    }
    if !node["window_properties"].is_null() && !node["window_properties"].is_object() {
        return Err("Invalid window properties".into());
    }
    let properties = &node["window_properties"];
    if !properties["class"].is_null() && !properties["class"].is_string() {
        return Err("Invalid application class".into());
    }
    Ok(())
}
fn active_outputs(outputs: &[Value]) -> Result<Vec<Value>> {
    let mut live_outputs = Vec::new();
    let mut output_ids = HashSet::new();
    for output in outputs {
        if !output.is_object()
            || (!output["active"].is_null() && !output["active"].is_boolean())
            || (!output["focused"].is_null() && !output["focused"].is_boolean())
        {
            return Err("Invalid output state".into());
        }
        let name = output["name"]
            .as_str()
            .filter(|name| !name.is_empty())
            .ok_or("Invalid or repeated output identity")?;
        if !output_ids.insert(name) {
            return Err("Invalid or repeated output identity".into());
        }
        let scale = if output["scale"].is_null() {
            1.0
        } else {
            numeric(&output["scale"]).ok_or("Invalid output scale")?
        };
        if scale <= 0.0 {
            return Err("Invalid output scale".into());
        }
        if output["active"] == true {
            live_outputs.push(json!({"id":name,"bounds":bounds(&output["rect"])? ,"scale":if output["scale"].is_null(){
                        json!(1)}else{output["scale"].clone()},"focused":output["focused"]==true}));
        }
    }
    Ok(live_outputs)
}
fn check_pairs(facts: &Facts) -> Result<()> {
    let mut pairs: HashMap<String, Vec<&Value>> = HashMap::new();
    for window in &facts.windows {
        if let Some(id) = window["pair"]["id"].as_str() {
            pairs.entry(id.into()).or_default().push(window);
        }
    }
    for members in pairs.values() {
        if members.len() != 2 {
            return Err("Incomplete paired membership".into());
        }
        let (a, b) = (members[0], members[1]);
        if a["pair"]["partner"] != b["id"]
            || b["pair"]["partner"] != a["id"]
            || a["pair"]["side"] == b["pair"]["side"]
            || a["pair"]["ratio"] != b["pair"]["ratio"]
            || a["space"] != b["space"]
            || a["output"] != b["output"]
        {
            return Err("Inconsistent paired membership".into());
        }
    }
    Ok(())
}
pub fn snapshot(tree: &Value, outputs: &[Value], epoch: &str) -> Result<Value> {
    if !tree.is_object() {
        return Err("Invalid compositor snapshot".into());
    }
    let mut facts = Facts {
        windows: Vec::new(),
        spaces: Vec::new(),
        seen: HashSet::new(),
        seen_spaces: HashSet::new(),
        extension: false,
        pairs: false,
    };
    walk(tree, None, None, false, &mut facts)?;
    let associations = contexts(&facts.windows, None)?;
    for window in &mut facts.windows {
        let key = window["id"].as_str().ok_or("Invalid window id")?;
        let context = &associations[key];
        for field in [
            "application_hint",
            "context_window",
            "parent",
            "main_window",
            "main_source",
        ] {
            window[field] = context[field].clone();
        }
    }

    let live_outputs = active_outputs(outputs)?;
    for space in &facts.spaces {
        if space["internal"] != true
            && !live_outputs
                .iter()
                .any(|output| output["id"] == space["output"])
        {
            return Err("Workspace references unavailable output".into());
        }
    }
    check_pairs(&facts)?;
    let keys = facts
        .windows
        .iter()
        .filter(|w| w["key"] == true)
        .map(|w| w["id"].clone())
        .collect::<Vec<_>>();
    if keys.len() > 1 {
        return Err("Ambiguous key-window snapshot".into());
    }
    Ok(
        json!({"schema_version":1,"backend":"sway","session_epoch":epoch,
                "observation":"sequential IPC samples; not an atomic revisioned broker snapshot",
                "windows":facts.windows,"spaces":facts.spaces,"outputs":live_outputs,
        "focus":{"key_window":keys.first(),"seat":"backend_default"},"capabilities":{"read_only":true,
            "placement_extension":facts.extension,"paired_placement_extension":facts.pairs,"application_registry":false,
            "atomic_snapshot":false,"per_seat_focus":false,"app_main_window":false},
        "unavailable":["Application lifetime and main-window identity require an application adapter",
            "Hidden, occluded and unknown minimised state must not be inferred from scratchpad membership",
            "Transport primitives do not constitute a running command broker"]}),
    )
}

fn workspace_id(node: &Value, output: &Option<String>, facts: &mut Facts) -> Result<String> {
    let id = integer(&node["id"]).ok_or("Invalid workspace identity")?;
    if !facts.seen_spaces.insert(id) || !node["name"].is_string() {
        return Err("Invalid workspace identity".into());
    }

    facts.spaces.push(
        json!({"id":format!("s-{id}"),"output":output,"internal":node["name"]=="__i3_scratch"}),
    );
    Ok(id.to_string())
}
