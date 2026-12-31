use super::*;

pub(super) fn current_workspace(f: &Fixture) -> Result<Value> {
    let value: Value = serde_json::from_str(&f.call("swaymsg", &["-t", "get_workspaces", "-r"])?)?;
    value
        .as_array()
        .ok_or("Workspaces")?
        .iter()
        .find(|w| w["focused"] == true)
        .cloned()
        .ok_or("Focused workspace missing".into())
}
pub(super) fn focused(f: &Fixture) -> Result<u64> {
    nodes(f)?
        .iter()
        .find(|n| n["focused"] == true && n["shell"] == "xdg_shell")
        .and_then(|n| n["id"].as_u64())
        .ok_or("Focused view missing".into())
}
pub(super) fn group(f: &Fixture, action: &str) -> Result<()> {
    let revision = f.tree()?["window_groups"]["revision"]
        .as_u64()
        .ok_or("Groups revision")?;
    request(f, &format!("lumen_window groups {revision} {action}"), None)?;
    Ok(())
}
pub(super) fn guard_rejected(f: &Fixture, packet: &[u8], label: &str) -> Result<()> {
    let before = f.tree()?;
    let command = lumen_window_policy::guard::command(packet)?;
    let output = Command::new("swaymsg")
        .args(["-r", &command])
        .env_clear()
        .envs(&f.vars)
        .output()?;
    let after = f.tree()?;
    let reply: Value = serde_json::from_slice(&output.stdout)?;
    save(
        &f.options.output.join(format!("{label}.json")),
        &json!({"before":before,"after":after,"reply":reply,"exit":output.status.code(),
                "stderr":String::from_utf8_lossy(&output.stderr)}),
    )?;
    require(
        output.status.code() == Some(2)
            && reply.as_array().is_some_and(|rows| rows.len() == 1)
            && reply[0]["success"] == false
            && reply[0]["error"] == "LFG_REJECTED: validation failed before any action",
        "Wrong native guard rejection",
    )?;
    require(
        before == after,
        "Rejected projection guard changed native state",
    )
}
