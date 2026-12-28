use super::*;
pub(super) fn sway_ipc(vars: &BTreeMap<String, String>, cmd: &str) -> Result<()> {
    let output = command(&resolve("swaymsg", vars)?, &[cmd], vars)?;
    let rows: Value = serde_json::from_str(&output)?;
    require(
        rows.as_array()
            .is_some_and(|rows| rows.iter().all(|row| row["success"] == true)),
        format!("Sway rejected {cmd}: {rows}"),
    )
}
pub(super) fn invoke(
    qml: &Path,
    vars: &BTreeMap<String, String>,
    method: &str,
    args: &[&str],
) -> Result<String> {
    let mut command_args = vec![
        "-p",
        qml.to_str().ok_or("QML path UTF-8")?,
        "ipc",
        "call",
        "consumerFit",
        method,
    ];
    command_args.extend_from_slice(args);
    command(&resolve("quickshell", vars)?, &command_args, vars)
}
pub(super) fn state(qml: &Path, vars: &BTreeMap<String, String>, name: &str) -> Result<Value> {
    Ok(serde_json::from_str(&invoke(qml, vars, "state", &[name])?)?)
}
pub(super) fn fit_complete(value: &Value, minimum: i64) -> bool {
    value["window"]["fit"]["completed"]
        .as_i64()
        .is_some_and(|count| count > minimum)
        && value["window"]["fit"]["busy"] == false
}
pub(super) fn all_nodes<'a>(node: &'a Value, output: &mut Vec<&'a Value>) {
    output.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                all_nodes(child, output);
            }
        }
    }
}
pub(super) fn window(vars: &BTreeMap<String, String>, title: &str) -> Result<Option<Value>> {
    let tree: Value = serde_json::from_str(&command(
        &resolve("swaymsg", vars)?,
        &["-r", "-t", "get_tree"],
        vars,
    )?)?;
    let mut nodes = Vec::new();
    all_nodes(&tree, &mut nodes);
    Ok(nodes
        .into_iter()
        .find(|node| node["app_id"] == "org.quickshell" && node["name"] == title)
        .cloned())
}
