use super::*;
pub(super) fn find_node(
    node: &Value,
    predicate: &impl Fn(&Value) -> bool,
    result: &mut Vec<Value>,
) {
    if predicate(node) {
        result.push(node.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            find_node(child, predicate, result);
        }
    }
}
pub(super) fn command_json(
    program: &Path,
    action: &str,
    input: &Value,
    values: &BTreeMap<String, String>,
) -> Result<Value> {
    let mut launch = Command::new("timeout");
    launch
        .arg("5s")
        .arg(program)
        .arg(action)
        .env_clear()
        .envs(values);
    launch
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = launch.spawn()?;
    child
        .stdin
        .take()
        .ok_or("State command stdin missing")?
        .write_all(input.to_string().as_bytes())?;
    let output = child.wait_with_output()?;
    require(
        output.status.success(),
        format!(
            "Desktop state {action} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(serde_json::from_slice(&output.stdout)?)
}
