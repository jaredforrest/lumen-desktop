use super::{Result, Row, Value};
struct Target<'a> {
    app: &'a str,
    title: &'a str,
    pid: u32,
    container: u64,
}

fn walk(
    node: &Value,
    workspace: Option<&Value>,
    floating: bool,
    target: &Target<'_>,
    matches: &mut Vec<Row>,
) {
    let workspace = if node["type"] == "workspace" {
        Some(node)
    } else {
        workspace
    };
    let floating = floating || node["type"] == "floating_con";
    if node["app_id"] == target.app
        && node["name"] == target.title
        && node["pid"].as_u64() == Some(target.pid as u64)
        && (target.container == 0 || node["id"].as_u64() == Some(target.container))
    {
        matches.push(Row {
            node: node.clone(),
            workspace: workspace.cloned(),
            presentation_workspace: None,
            floating,
        });
    }
    for kind in ["nodes", "floating_nodes"] {
        if let Some(children) = node[kind].as_array() {
            for child in children {
                walk(child, workspace, floating, target, matches);
            }
        }
    }
}
pub(super) fn matching(tree: &Value, app: &str, title: &str, pid: u32, container: u64) -> Vec<Row> {
    let mut rows = Vec::new();
    let target = Target {
        app,
        title,
        pid,
        container,
    };
    walk(tree, None, false, &target, &mut rows);
    rows
}
pub(super) fn exact(tree: &Value, app: &str, title: &str, pid: u32, container: u64) -> Result<Row> {
    let mut rows = matching(tree, app, title, pid, container);
    if rows.len() != 1 {
        return Err("Owned window is unavailable or ambiguous".into());
    }
    let mut row = rows.remove(0);
    if let Some(p) = lumen_window_policy::projection::parse(&row.node)? {
        if p.enabled {
            if !p.supported {
                return Err("Unsupported projection fitting".into());
            }
            let placement = p.effective_workspace.ok_or("Missing effective workspace")?;
            fn workspace(node: &Value, id: u64, name: &str) -> Option<Value> {
                if node["type"] == "workspace"
                    && node["id"].as_u64() == Some(id)
                    && node["name"] == name
                {
                    return Some(node.clone());
                }
                for key in ["nodes", "floating_nodes"] {
                    for child in node[key].as_array().into_iter().flatten() {
                        if let Some(found) = workspace(child, id, name) {
                            return Some(found);
                        }
                    }
                }
                None
            }
            row.presentation_workspace = Some(
                workspace(tree, placement.id, &placement.name)
                    .ok_or("Effective workspace is unavailable")?,
            );
        }
    }
    Ok(row)
}
