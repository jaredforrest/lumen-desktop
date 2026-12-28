use serde_json::Value;
pub mod guard;
pub mod projection;
pub type Result<T> = std::result::Result<T, String>;
#[derive(Clone)]
struct Window<'a> {
    node: &'a Value,
    workspace: String,
}
impl Window<'_> {
    fn id(&self) -> Result<i64> {
        self.node["id"]
            .as_i64()
            .ok_or("Invalid window identity".into())
    }
    fn title(&self) -> &str {
        self.node["name"].as_str().unwrap_or("")
    }
    fn identity(&self) -> &str {
        self.node["app_id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| self.node["window_properties"]["class"].as_str())
            .unwrap_or("")
    }
    fn state(&self) -> &Value {
        &self.node["lumen_state"]
    }
    fn restored_workspace(&self) -> &str {
        self.state()["restore_workspace"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.workspace)
    }
    fn effective_workspace(&self) -> Result<String> {
        projection::workspace(self.node, self.restored_workspace())
    }
    fn policy_workspace(&self, switch_space: bool) -> Result<String> {
        if switch_space {
            projection::parse(self.node)?;
            Ok(self.restored_workspace().to_owned())
        } else {
            self.effective_workspace()
        }
    }
}

fn walk<'a>(node: &'a Value, workspace: &str, output: &mut Vec<Window<'a>>) {
    let workspace = if node["type"] == "workspace" {
        node["name"].as_str().unwrap_or("")
    } else {
        workspace
    };
    output.push(Window {
        node,
        workspace: workspace.to_string(),
    });
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                walk(child, workspace, output);
            }
        }
    }
}
fn windows(tree: &Value) -> Vec<Window<'_>> {
    let mut output = Vec::new();
    walk(tree, "", &mut output);
    output
}
fn relation(node: &Value) -> Result<(Option<i64>, Option<bool>)> {
    let value = &node["lumen_relationships"];
    if value.is_null() {
        return Ok((None, None));
    }
    let valid = value.is_object()
        && value["version"].as_i64() == Some(1)
        && value["parent_supported"].is_boolean()
        && (value["parent"].is_null() || value["parent"].as_i64().is_some_and(|id| id >= 0))
        && (value["modal"].is_null() || value["modal"].is_boolean());
    if !valid
        || (value["parent_supported"] == false
            && (!value["parent"].is_null() || !value["modal"].is_null()))
    {
        return Err("Invalid native window relationships".into());
    }
    Ok((value["parent"].as_i64(), value["modal"].as_bool()))
}
fn modal_target<'a>(all: &[Window<'a>], chosen: Window<'a>) -> Result<Window<'a>> {
    let mut observed = Vec::new();
    for window in all {
        if window.node["app_id"].is_null()
            && window.node["window"].is_null()
            && window.node["window_properties"].is_null()
        {
            continue;
        }
        let (parent, modal) = relation(window.node)?;
        observed.push((window.clone(), parent, modal));
    }
    let mut target = chosen.id()?;
    let mut seen = std::collections::HashSet::new();
    loop {
        if !seen.insert(target) {
            return Err("Cyclic modal parent graph".into());
        }
        let children = observed
            .iter()
            .filter(|(_, parent, modal)| *parent == Some(target) && *modal == Some(true))
            .collect::<Vec<_>>();
        if children.len() > 1 {
            return Err("Ambiguous modal descendants".into());
        }
        if let Some((child, _, _)) = children.first() {
            target = child.id()?;
        } else {
            break;
        }
    }
    observed
        .into_iter()
        .find(|(window, _, _)| window.id().ok() == Some(target))
        .map(|entry| entry.0)
        .ok_or("Activation target is unavailable".into())
}
fn exact<'a>(all: &'a [Window<'a>], app: &str, title: &str) -> Vec<Window<'a>> {
    all.iter()
        .filter(|window| window.identity() == app && window.title() == title)
        .cloned()
        .collect()
}
mod focus;
mod native;
pub use focus::{app_focus_command, focus_command, titles, visibility_command};
pub use native::{NativePlan, native_focus_plan};

fn current_workspace(all: &[Window<'_>], switch_space: bool) -> Result<Option<String>> {
    all.iter()
        .find(|window| window.node["focused"] == true && !window.workspace.is_empty())
        .map(|window| window.policy_workspace(switch_space))
        .transpose()
}
#[cfg(test)]
mod tests;
