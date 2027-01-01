use super::*;

pub(super) fn first_file(root: &Path, prefix: &str, suffix: &str) -> Result<Option<PathBuf>> {
    for entry in fs::read_dir(root)?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(prefix) && !name.ends_with(suffix) {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}
pub(super) fn call(
    program: &Path,
    args: &[&str],
    values: &BTreeMap<String, String>,
) -> Result<String> {
    let mut timed = Command::new("timeout");
    timed.arg("5s").arg(program);
    let output = timed.args(args).env_clear().envs(values).output()?;
    if !output.status.success() {
        return Err(fail(format!(
            "{} {:?} failed: {}",
            program.display(),
            args,
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
pub(super) fn find_node(node: &Value, predicate: &impl Fn(&Value) -> bool) -> Option<Value> {
    if predicate(node) {
        return Some(node.clone());
    }
    children(node).find_map(|child| find_node(child, predicate))
}

fn children(node: &Value) -> impl Iterator<Item = &Value> {
    ["nodes", "floating_nodes"]
        .into_iter()
        .flat_map(|key| node[key].as_array().into_iter().flatten())
}
pub(super) fn workspace_node(node: &Value, target: i64, current: &str) -> Option<String> {
    let current = if node["type"] == "workspace" {
        node["name"].as_str().unwrap_or(current)
    } else {
        current
    };
    if node["id"].as_i64() == Some(target) {
        return Some(current.to_owned());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            if let Some(found) = workspace_node(child, target, current) {
                return Some(found);
            }
        }
    }
    None
}
