use super::*;
pub(super) fn s(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| fail("Invalid fixture path"))
}
pub(super) fn truth(value: bool, label: &str) -> Result<()> {
    if value { Ok(()) } else { Err(fail(label)) }
}
pub(super) fn ipc(
    qml: &Path,
    envs: &BTreeMap<String, String>,
    method: &str,
    args: &[&str],
) -> Result<String> {
    let mut argv = vec!["-p", s(qml)?, "ipc", "call", "confirmationProof", method];
    argv.extend_from_slice(args);
    call(Path::new("quickshell"), &argv, envs)
}
pub(super) fn state(qml: &Path, envs: &BTreeMap<String, String>) -> Result<Value> {
    Ok(serde_json::from_str(&ipc(qml, envs, "status", &[])?)?)
}
pub(super) fn nodes<'a>(node: &'a Value, all: &mut Vec<&'a Value>) {
    if !node["app_id"].is_null() {
        all.push(node);
    }
    for kind in ["nodes", "floating_nodes"] {
        if let Some(children) = node[kind].as_array() {
            for child in children {
                nodes(child, all);
            }
        }
    }
}
pub(super) fn tree(envs: &BTreeMap<String, String>, sway: &Path) -> Result<Value> {
    let swaymsg = sway.with_file_name("swaymsg");
    Ok(serde_json::from_str(&call(
        &swaymsg,
        &["-r", "-t", "get_tree"],
        envs,
    )?)?)
}
pub(super) fn mapped(
    envs: &BTreeMap<String, String>,
    sway: &Path,
    pid: u32,
) -> Result<Option<Value>> {
    let current = tree(envs, sway)?;
    let mut all = Vec::new();
    nodes(&current, &mut all);
    Ok(all
        .into_iter()
        .find(|n| n["pid"] == pid && n["rect"]["width"].as_i64().is_some_and(|w| w > 0))
        .cloned())
}
pub(super) fn client_state(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
pub(super) fn open(qml: &Path, envs: &BTreeMap<String, String>, node: &Value) -> Result<()> {
    ipc(
        qml,
        envs,
        "openConfirmation",
        &[
            node["app_id"].as_str().ok_or("app id")?,
            node["name"].as_str().ok_or("title")?,
        ],
    )?;
    wait("production confirmation", || {
        let v = state(qml, envs)?;
        Ok((v["phase"] == "ready" && v["focus"] == "Cancel").then_some(()))
    })
}
pub(super) fn confirm(
    qml: &Path,
    envs: &BTreeMap<String, String>,
    keyboard: &mut Keyboard,
) -> Result<()> {
    keyboard.special("Tab")?;
    wait("Force Quit keyboard focus", || {
        Ok((state(qml, envs)?["focus"] == "Force Quit").then_some(()))
    })?;
    keyboard.special("space")
}
