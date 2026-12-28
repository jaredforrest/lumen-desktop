use super::*;
fn all_nodes<'a>(node: &'a Value, output: &mut Vec<&'a Value>) {
    if node.get("app_id").is_some() {
        output.push(node);
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                all_nodes(child, output);
            }
        }
    }
}
fn audit(
    shell: &Managed,
    vars: &BTreeMap<String, String>,
    method: &str,
    args: &[&str],
) -> Result<String> {
    let quickshell = resolve("quickshell", vars)?;
    let pid = shell.0.id().to_string();
    let mut command_args = vec!["ipc", "--pid", pid.as_str(), "call", "historyAudit", method];
    command_args.extend_from_slice(args);
    command(&quickshell, &command_args, vars)
}
pub(super) fn state(shell: &Managed, vars: &BTreeMap<String, String>) -> Result<Value> {
    Ok(serde_json::from_str(&audit(shell, vars, "status", &[])?)?)
}
pub(super) fn keys(vars: &BTreeMap<String, String>, args: &[&str]) -> Result<()> {
    command(&resolve("wtype", vars)?, args, vars).map(|_| ())
}
pub(super) fn toggle(vars: &BTreeMap<String, String>) -> Result<()> {
    keys(
        vars,
        &[
            "-M", "logo", "-P", "Super_L", "-k", "space", "-p", "Super_L", "-m", "logo",
        ],
    )
}
pub(super) fn recall(vars: &BTreeMap<String, String>, delta: i8) -> Result<()> {
    keys(
        vars,
        &[
            "-M",
            "alt",
            "-P",
            "Alt_L",
            "-k",
            if delta > 0 { "Up" } else { "Down" },
            "-p",
            "Alt_L",
            "-m",
            "alt",
        ],
    )
}
pub(super) fn type_query(
    shell: &Managed,
    vars: &BTreeMap<String, String>,
    text: &str,
) -> Result<()> {
    keys(vars, &["-M", "ctrl", "a", "-m", "ctrl"])?;
    keys(vars, &[text])?;
    wait("typed query", || {
        Ok((state(shell, vars)?["query"] == text).then_some(()))
    })
}
pub(super) fn saved(path: &Path) -> Result<Value> {
    if path.exists() {
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    } else {
        Ok(json!([]))
    }
}
pub(super) fn start_shell(
    index: u8,
    source: &Path,
    out: &Path,
    vars: &BTreeMap<String, String>,
) -> Result<Managed> {
    Managed::launch(
        &resolve("quickshell", vars)?,
        &["-p", &source.display().to_string()],
        vars,
        &out.join(format!("shell-{index}.log")),
    )
}
pub(super) fn state_wait(
    shell: &Managed,
    vars: &BTreeMap<String, String>,
    label: &str,
    predicate: impl Fn(&Value) -> bool,
) -> Result<Value> {
    wait(label, || {
        let current = state(shell, vars)?;
        Ok(predicate(&current).then_some(current))
    })
}
pub(super) fn pointer_button(
    text: &str,
    shell: &Managed,
    pointer: &mut Managed,
    vars: &BTreeMap<String, String>,
) -> Result<()> {
    let point: Value = wait("enabled settings button", || {
        let value: Value = serde_json::from_str(&audit(shell, vars, "button", &[text])?)?;
        Ok((value["enabled"] == true).then_some(value))
    })?;
    let (x, y) = coordinates(&point, vars)?;
    command(
        &resolve("swaymsg", vars)?,
        &[
            "seat seat0 cursor set",
            &x.round().to_string(),
            &y.round().to_string(),
        ],
        vars,
    )?;
    pointer.send("m 0.5 0.5\n")?;
    pause(120);
    pointer.send("p\n")?;
    pause(120);
    pointer.send("r\n")?;
    Ok(())
}
fn coordinates(point: &Value, vars: &Environment) -> Result<(f64, f64)> {
    let tree: Value = serde_json::from_str(&command(
        &resolve("swaymsg", vars)?,
        &["-r", "-t", "get_tree"],
        vars,
    )?)?;
    let mut nodes = Vec::new();
    all_nodes(&tree, &mut nodes);
    let node = nodes
        .into_iter()
        .find(|node| node["name"] == "System Settings")
        .ok_or("Settings window missing")?;
    let x = node["rect"]["x"].as_f64().ok_or("Window x")?
        + node["window_rect"]["x"].as_f64().ok_or("Client x")?
        + point["x"].as_f64().ok_or("Button x")?;
    let y = node["rect"]["y"].as_f64().ok_or("Window y")?
        + node["window_rect"]["y"].as_f64().ok_or("Client y")?
        + point["y"].as_f64().ok_or("Button y")?;
    Ok((x, y))
}
