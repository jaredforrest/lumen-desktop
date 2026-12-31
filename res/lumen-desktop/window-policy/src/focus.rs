use super::{Result, Value, Window, current_workspace, exact, modal_target, windows};
pub fn focus_command(
    tree: &Value,
    app: &str,
    title: &str,
    action: Option<&str>,
) -> Result<Option<String>> {
    let all = windows(tree);
    let candidates = exact(&all, app, title);
    if action.is_none()
        && candidates
            .iter()
            .any(|window| window.node["focused"] == true)
    {
        return Ok(None);
    }
    let chosen = match candidates.as_slice() {
        [] => return Err("The requested window is no longer available".into()),
        [chosen] => chosen.clone(),
        _ => return Err("Window identity is ambiguous; select it in Window Overview".into()),
    };
    if let Some(action) = action {
        if !["close", "minimize", "fill", "fullscreen"].contains(&action) {
            return Err("Unsupported window action".into());
        }
        return Ok(Some(format!(
            "[con_id={}] lumen_window {action}",
            chosen.id()?
        )));
    }
    let chosen = modal_target(&all, chosen)?;
    let restore = if chosen.workspace == "__i3_scratch" {
        "scratchpad show, "
    } else {
        ""
    };
    Ok(Some(format!("[con_id={}] {restore}focus", chosen.id()?)))
}
pub fn titles(value: &Value) -> Result<Vec<String>> {
    value
        .as_array()
        .ok_or("Application window titles must be a list of strings")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or("Application window titles must be a list of strings".into())
        })
        .collect()
}
fn eligible_windows<'a>(
    all: &[Window<'a>],
    app: &str,
    titles: &[String],
    switch_space: bool,
    current: Option<&str>,
) -> Result<(Vec<Window<'a>>, String)> {
    let candidates = all
        .iter()
        .filter(|window| {
            window.identity() == app && titles.iter().any(|title| title == window.title())
        })
        .cloned()
        .collect::<Vec<_>>();
    let unhide = candidates
        .iter()
        .filter(|window| window.state()["hidden"] == true)
        .map(|window| format!("[con_id={}] lumen_window unhide", window.id().unwrap()))
        .collect::<Vec<_>>()
        .join("; ");
    let candidates = if switch_space {
        candidates
    } else {
        let current = current.ok_or("The active workspace could not be determined")?;
        candidates
            .into_iter()
            .map(|window| Ok((window.effective_workspace()? == current).then_some(window)))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .flatten()
            .collect()
    };
    Ok((candidates, unhide))
}
pub fn app_focus_command(
    tree: &Value,
    app: &str,
    titles: &[String],
    switch_space: bool,
) -> Result<Option<String>> {
    let all = windows(tree);
    let current = current_workspace(&all, switch_space)?;
    let (candidates, unhide) =
        eligible_windows(&all, app, titles, switch_space, current.as_deref())?;
    if candidates.is_empty() {
        return Ok((!unhide.is_empty()).then_some(unhide));
    }
    for title in titles {
        let matches = candidates
            .iter()
            .filter(|window| window.title() == title)
            .collect::<Vec<_>>();
        if matches.len() > 1 {
            return Err("Window identity is ambiguous; select it in Window Overview".into());
        }
        if let Some(first) = matches.first() {
            let chosen = modal_target(&all, (*first).clone())?;
            let workspace = chosen.restored_workspace();
            let effective_workspace = chosen.policy_workspace(switch_space)?;
            if !switch_space && Some(effective_workspace.as_str()) != current.as_deref() {
                return Ok((!unhide.is_empty()).then_some(unhide));
            }
            if chosen.node["focused"] == true {
                return Ok((!unhide.is_empty()).then_some(unhide));
            }
            let scratch = chosen.state()["minimised"] == true
                || (workspace == "__i3_scratch" && chosen.state()["hidden"] != true);
            let command = format!(
                "[con_id={}] {}focus",
                chosen.id()?,
                if scratch { "scratchpad show, " } else { "" }
            );
            return Ok(Some(if unhide.is_empty() {
                command
            } else {
                format!("{unhide}; {command}")
            }));
        }
    }
    Ok(None)
}
pub fn visibility_command(
    tree: &Value,
    app: &str,
    titles: &[String],
    action: &str,
) -> Result<Option<String>> {
    if !["hide", "hide-others"].contains(&action) {
        return Err("Unsupported application visibility action".into());
    }
    let mut targets = Vec::new();
    for window in windows(tree) {
        if window.node["pid"].as_i64().is_none_or(|pid| pid == 0)
            || window.node["id"].as_i64().is_none_or(|id| id == 0)
        {
            continue;
        }
        let belongs =
            window.identity() == app && titles.iter().any(|title| title == window.title());
        if belongs == (action == "hide") {
            if window.state()["version"].as_i64() != Some(1) {
                return Err(
                    "This compositor does not support independent application hiding".into(),
                );
            }
            targets.push(format!("[con_id={}] lumen_window hide", window.id()?));
        }
    }
    Ok((!targets.is_empty()).then(|| targets.join("; ")))
}
