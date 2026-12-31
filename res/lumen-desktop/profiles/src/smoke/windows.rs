use super::{Child, Command, Duration, ProfileResult, Value, thread};
use std::process::ExitStatus;
fn windows(pid: u32) -> ProfileResult<Vec<i64>> {
    let output = Command::new("swaymsg")
        .args(["-r", "-t", "get_tree"])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("Sway tree query failed".into());
    }
    let tree: Value = serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())?;
    fn visit(node: &Value, pid: u32, ids: &mut Vec<i64>) {
        if node["pid"].as_u64() == Some(u64::from(pid))
            && ["con", "floating_con"].contains(&node["type"].as_str().unwrap_or(""))
        {
            if let Some(id) = node["id"].as_i64() {
                ids.push(id);
            }
        }
        for key in ["nodes", "floating_nodes"] {
            if let Some(children) = node[key].as_array() {
                for child in children {
                    visit(child, pid, ids);
                }
            }
        }
    }
    let mut ids = Vec::new();
    visit(&tree, pid, &mut ids);
    Ok(ids)
}

pub(super) fn open_and_close(child: &mut Child, app: &str) -> ProfileResult<ExitStatus> {
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    while windows(child.id())?.is_empty() {
        if child
            .try_wait()
            .map_err(|error| error.to_string())?
            .is_some()
        {
            return Err(format!("{app} failed to open an isolated window"));
        }
        if std::time::Instant::now() >= deadline {
            return Err(format!("{app} window timeout"));
        }
        thread::sleep(Duration::from_millis(200));
    }
    thread::sleep(Duration::from_secs(2));
    for id in windows(child.id())? {
        let status = Command::new("swaymsg")
            .args([format!("[con_id={id}]"), "kill".into()])
            .status()
            .map_err(|error| error.to_string())?;
        if !status.success() {
            return Err("Sway could not close the test window".into());
        }
    }
    wait_for_close(child)
}
fn wait_for_close(child: &mut Child) -> ProfileResult<ExitStatus> {
    let deadline = std::time::Instant::now() + Duration::from_secs(12);
    while child
        .try_wait()
        .map_err(|error| error.to_string())?
        .is_none()
        && std::time::Instant::now() < deadline
    {
        for id in windows(child.id())? {
            let _ = Command::new("swaymsg")
                .args([format!("[con_id={id}]"), "focus".into()])
                .status();
            let _ = Command::new("wtype")
                .args(["-M", "ctrl", "-k", "q", "-m", "ctrl"])
                .status();
        }
        thread::sleep(Duration::from_millis(400));
    }
    child
        .try_wait()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Application did not close".into())
}
