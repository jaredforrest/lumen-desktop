use super::{
    PathBuf, Policy, Result, command, display_runtime, env, epoch, json, membership_command,
    socket, sway, windows,
};
pub(super) fn state_path(args: &mut Vec<String>) -> Result<PathBuf> {
    let state = if args.first().is_some_and(|arg| arg == "--state") {
        if args.len() < 2 {
            return Err("Missing desktop state path".into());
        }
        let path = PathBuf::from(args.remove(1));
        args.remove(0);
        path
    } else {
        PathBuf::from(env::var_os("XDG_STATE_HOME").unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default())
                .join(".local/state")
                .into_os_string()
        }))
        .join("lumen-desktop/spaces.json")
    };
    Ok(state)
}
pub(super) fn assign(policy: &mut Policy, args: &[String]) -> Result<()> {
    let app = args.get(1).ok_or("Missing application")?;
    let kind = args.get(2).ok_or("Missing assignment kind")?;
    let tree = sway(&["-t", "get_tree"])?;
    if kind == "all"
        && windows(&tree).iter().any(|node| {
            lumen_spaces::projection::grouped_assignment_blocked(node)
                && Policy::application(node).as_deref() == Some(app)
        })
    {
        return Err("Turn off window groups before assigning all desktops".into());
    }
    policy.assign(app, kind, args.get(3).map(String::as_str))?;
    let identity = epoch(&socket()?)?;
    lumen_spaces::reconcile_membership_observed(
        policy,
        &tree,
        &identity,
        &sway(&["-t", "get_version"])?,
        membership_command,
    )?;
    Ok(())
}
pub(super) fn switch(policy: &Policy, args: &[String]) -> Result<()> {
    let direction = args
        .get(1)
        .map(String::as_str)
        .ok_or("Missing switch direction")?;
    if !matches!(direction, "previous" | "next") {
        return Err("Invalid switch direction".into());
    }
    if let Some(ws) = policy.workspaces.iter().find(|ws| ws["focused"] == true) {
        let output = ws["output"].as_str().ok_or("Invalid desktop output")?;
        let order = policy.order(Some(output));
        let key = policy
            .current
            .get(&ws["id"].as_i64().ok_or("Invalid desktop id")?)
            .ok_or("Unknown desktop")?;
        let index = order
            .iter()
            .position(|item| item == key)
            .ok_or("Unknown desktop")?;
        let target = if direction == "previous" {
            index.checked_sub(1)
        } else {
            index.checked_add(1).filter(|next| *next < order.len())
        };
        if let Some(target) = target {
            let desktop = policy.desktop(&order[target], true)?;
            let operation = display_runtime::activation(&policy, &desktop, &mut |args| sway(args))?
                .unwrap_or_else(|| format!("workspace {}", json!(desktop["name"])));
            command(&operation)?;
        }
    }
    Ok(())
}
pub(super) fn ordering(policy: &mut Policy, args: &[String]) -> Result<()> {
    let auto = match args.get(1).map(String::as_str) {
        Some("true") => true,
        Some("false") => false,
        _ => return Err("Invalid desktop ordering".into()),
    };
    policy.configure(auto)
}
