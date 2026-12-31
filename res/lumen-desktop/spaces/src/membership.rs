use super::{HashSet, Policy, Value, fs, json, projection};
pub fn windows(tree: &Value) -> Vec<Value> {
    let grouped = tree["window_groups"]["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|group| group["members"].as_array().into_iter().flatten())
        .filter_map(|member| member["id"].as_u64())
        .collect::<HashSet<_>>();
    fn walk(
        node: &Value,
        workspace: &str,
        output: &str,
        floating: Option<u64>,
        groups: &HashSet<u64>,
        found: &mut Vec<Value>,
    ) {
        let workspace = if node["type"] == "workspace" {
            node["name"].as_str().unwrap_or(workspace)
        } else {
            workspace
        };
        let output = if node["type"] == "output" {
            node["name"].as_str().unwrap_or(output)
        } else {
            output
        };
        if node["pid"].as_u64().is_some_and(|pid| pid > 0)
            && (node["app_id"].is_string() || !node["window"].is_null())
        {
            let mut item = node.clone();
            item["_workspace"] = json!(workspace);
            item["_output"] = json!(output);
            item["_floating"] = json!(floating == node["id"].as_u64());
            item["_grouped"] = json!(node["id"].as_u64().is_some_and(|id| groups.contains(&id)));
            found.push(item);
        }
        if let Some(children) = node["nodes"].as_array() {
            for child in children {
                walk(child, workspace, output, floating, groups, found);
            }
        }
        if let Some(children) = node["floating_nodes"].as_array() {
            for child in children {
                walk(
                    child,
                    workspace,
                    output,
                    child["id"].as_u64(),
                    groups,
                    found,
                );
            }
        }
    }
    let mut found = Vec::new();
    walk(tree, "", "", None, &grouped, &mut found);
    found
}
pub fn membership_reason(node: &Value) -> Option<&'static str> {
    let relation = &node["lumen_relationships"];
    let state = &node["lumen_state"];
    if relation["parent_supported"] != true {
        return Some("Window relationships are unavailable for this application");
    }
    if !relation["parent"].is_null() || relation["modal"] == true {
        return Some("Owned and modal windows retain their parent placement");
    }
    if node["_grouped"] == true {
        return Some("Turn off window groups before assigning all desktops");
    }
    if node["_floating"] != true {
        return Some("Tiled windows retain their layout; float the window to use all desktops");
    }
    let pair = &node["lumen_pair"];
    if node["fullscreen_mode"].as_i64().unwrap_or(0) != 0
        || !pair["id"].is_null()
        || pair["survivor"] == true
    {
        return Some("Full screen and paired windows retain their saved placement");
    }
    if node["_workspace"] == "__i3_scratch"
        || ["minimised", "filled", "hidden", "desktop_hidden"]
            .iter()
            .any(|key| state[*key] == true)
    {
        return Some("Restore this window before assigning all desktops");
    }
    None
}
pub fn process_instance(node: &Value, epoch: &str) -> Option<Value> {
    let pid = node["pid"].as_u64().filter(|pid| *pid > 0)?;
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let start = stat.rsplit_once(')')?.1.split_whitespace().nth(19)?;
    Some(json!({"epoch":epoch,"id":node["id"],"pid":pid,"start":start}))
}
pub fn membership(policy: &Policy, node: &Value, epoch: &str) -> Value {
    let app = Policy::application(node).unwrap_or_default();
    if policy.state["assignments"][&app]["kind"] != "all" {
        return json!({"status":"unassigned"});
    }
    match projection::membership(node) {
        Ok(Some(value)) => return value,
        Err(_) => {
            return json!({"status":"pending","reason":"Native presentation metadata is invalid"});
        }
        Ok(None) => {}
    }
    if let Some(reason) = membership_reason(node) {
        return json!({"status":"pending","reason":reason});
    }
    if process_instance(node, epoch).is_none() {
        return json!({"status":"pending","reason":"The application process instance is unavailable"});
    }
    if node["sticky"] == true {
        json!({"status":"active","reason":"Every desktop on this window’s current display"})
    } else {
        json!({"status":"pending","reason":"Waiting for native membership"})
    }
}
