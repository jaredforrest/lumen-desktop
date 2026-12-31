use super::{Result, Value, Window, current_workspace, modal_target, windows};
/// Native identity validation belongs to the caller; this shared policy keeps
/// modal redirection, application unhiding and workspace restoration consistent.
pub struct NativePlan {
    pub command: Option<String>,
    pub actions: Vec<Value>,
    pub target: Value,
    pub focus_allowed: bool,
}
pub fn native_focus_plan(
    tree: &Value,
    id: i64,
    unhide_ids: &[i64],
    switch_space: bool,
) -> Result<NativePlan> {
    let all = windows(tree);
    let chosen = all
        .iter()
        .find(|window| window.id().ok() == Some(id))
        .cloned()
        .ok_or("The captured window is no longer available")?;
    let target = modal_target(&all, chosen)?;
    let current = current_workspace(&all, switch_space)?;
    let target_scope = target.policy_workspace(switch_space)?;
    let allowed = switch_space
        || current
            .as_deref()
            .is_some_and(|workspace| workspace == target_scope);
    if !switch_space && current.is_none() {
        return Err("The active workspace could not be determined".into());
    }
    let mut commands = Vec::new();
    let mut actions = Vec::new();
    restore(&all, unhide_ids, &target, &mut commands, &mut actions)?;
    if allowed && target.node["focused"] != true {
        let workspace = target.restored_workspace();
        let scratch = target.state()["minimised"] == true
            || (workspace == "__i3_scratch" && target.state()["hidden"] != true);
        commands.push(format!(
            "[con_id={}] {}focus",
            target.id()?,
            if scratch { "scratchpad show, " } else { "" }
        ));
        if scratch {
            actions.push(serde_json::json!({"op":"show","conId":target.id()?}));
        }
        actions.push(serde_json::json!({"op":"focus","conId":target.id()?}));
    }
    Ok(NativePlan {
        command: (!commands.is_empty()).then(|| commands.join("; ")),
        actions,
        target: target.node.clone(),
        focus_allowed: allowed,
    })
}

fn restore(
    all: &[Window<'_>],
    unhide_ids: &[i64],
    target: &Window<'_>,
    commands: &mut Vec<String>,
    actions: &mut Vec<Value>,
) -> Result<()> {
    for window in all {
        if (unhide_ids.contains(&window.id().unwrap_or(-1)) || window.id().ok() == target.id().ok())
            && window.state()["hidden"] == true
        {
            if window.state()["version"] != 1 {
                return Err("The compositor cannot restore this hidden application".into());
            }
            commands.push(format!("[con_id={}] lumen_window unhide", window.id()?));
            actions.push(serde_json::json!({"op":"unhide","conId":window.id()?}));
        }
    }
    Ok(())
}
