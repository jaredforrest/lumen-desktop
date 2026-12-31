use super::migration::migrate;
use super::{
    Policy, Result, Value, activate_desktop, check_epoch, checked, json, run, snapshot,
};
fn any_source(rows: &[Value], source: &str) -> bool {
    rows.iter().any(|row| {
        row["workspace"] == source
            || row["restores"]
                .as_array()
                .is_some_and(|names| names.iter().any(|name| name == source))
    })
}
pub(super) fn remove_desktop(model: &mut Policy, data: &Value, epoch: &str) -> Result<Value> {
    let revision = data["revision"]
        .as_i64()
        .ok_or("Invalid desktop revision")?;
    model.require_revision(revision)?;
    check_epoch(data, epoch)?;
    let (source, target) = endpoints(model, data)?;
    let occupants = relocate(model, data, epoch, &source, &target)?;
    let source_name = source["name"].as_str().ok_or("Invalid source desktop")?;
    restore(model, &target, source_name)?;
    check_epoch(data, epoch)?;
    let final_state = snapshot(model, true)?;
    verify(&final_state, source_name)?;
    retire(model, &final_state, &source, &target)?;
    Ok(
        json!({"ok":true,"moved":occupants.iter().map(|row|row["id"].clone()).collect::<Vec<_>>(),
                "removed":source["logicalId"]}),
    )
}
fn endpoints(model: &Policy, data: &Value) -> Result<(Value, Value)> {
    if run(&["-t", "get_version"])?["desktop_rehome"] != true {
        return Err(
            "This compositor cannot safely migrate all saved window placements; restart into the updated compositor"
                .into());
    }
    let source = model.desktop(
        data["source"].as_str().ok_or("Missing source desktop")?,
        true,
    )?;
    let target = model.desktop(
        data["destination"]
            .as_str()
            .ok_or("Missing destination desktop")?,
        true,
    )?;
    if source["logicalId"] == target["logicalId"] || source["outputId"] != target["outputId"] {
        return Err("Choose a different surviving desktop on the same display".into());
    }
    Ok((source, target))
}
fn occupants(model: &Policy, source_name: &str) -> Result<Vec<Value>> {
    let captured = snapshot(model, true)?;
    let all = captured["windows"]
        .as_array()
        .ok_or("Invalid desktop windows")?;
    let occupants = all
        .iter()
        .filter(|row| {
            row["workspace"] == source_name
                || row["restores"]
                    .as_array()
                    .is_some_and(|names| names.iter().any(|name| name == source_name))
        })
        .cloned()
        .collect::<Vec<_>>();
    if all.iter().any(|row| {
        row["paired"] == true && (row["pairRestore"].is_null() || row["pairRestore"] == source_name)
    }) {
        return Err("Leave paired layout before removing its saved desktop".into());
    }
    if occupants
        .iter()
        .any(|row| row["fullscreen"].as_i64().unwrap_or(0) != 0 || row["paired"] == true)
    {
        return Err("Leave full screen or paired layout before removing this desktop".into());
    }
    Ok(occupants)
}
fn restore(model: &Policy, target: &Value, source_name: &str) -> Result<()> {
    let fresh = snapshot(model, true)?;
    let fresh_rows = fresh["windows"]
        .as_array()
        .ok_or("Invalid desktop windows")?;
    if any_source(fresh_rows, source_name) {
        return Err(
            "The desktop changed during removal; desktop retained and moved windows preserved"
                .into(),
        );
    }
    let focused = fresh["workspaces"]
        .as_array()
        .and_then(|rows| rows.iter().find(|ws| ws["focused"] == true))
        .cloned();
    let visible = fresh["workspaces"].as_array().is_some_and(|rows| {
        rows.iter()
            .any(|ws| ws["name"] == source_name && (ws["visible"] == true || ws["focused"] == true))
    });
    if visible {
        activate_desktop(&target)?;
        if let Some(focused) = focused.filter(|ws| ws["name"] != source_name) {
            refocus(&focused)?;
        }
    }
    Ok(())
}
fn verify(final_state: &Value, source_name: &str) -> Result<()> {
    if final_state["windows"].as_array().is_some_and(|rows| {
        any_source(rows, source_name)
            || rows.iter().any(|row| {
                row["paired"] == true
                    && (row["pairRestore"].is_null() || row["pairRestore"] == source_name)
            })
    }) {
        return Err(
            "The desktop changed during removal; desktop retained and moved windows preserved"
                .into(),
        );
    }
    if final_state["workspaces"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|ws| ws["name"] == source_name))
    {
        return Err("The compositor still contains this desktop; desktop retained".into());
    }
    Ok(())
}
fn retire(model: &mut Policy, final_state: &Value, source: &Value, target: &Value) -> Result<()> {
    let outputs = run(&["-t", "get_outputs"])?;
    model.reconcile(
        final_state["workspaces"]
            .as_array()
            .ok_or("Invalid desktop workspaces")?,
        outputs.as_array().ok_or("Invalid desktop outputs")?,
    )?;
    model.remove(
        source["logicalId"]
            .as_str()
            .ok_or("Invalid desktop source")?,
        target["logicalId"]
            .as_str()
            .ok_or("Invalid desktop target")?,
        model.state["revision"].as_i64().unwrap_or(-1),
    )?;
    Ok(())
}
fn relocate(
    model: &Policy,
    data: &Value,
    epoch: &str,
    source: &Value,
    target: &Value,
) -> Result<Vec<Value>> {
    let source_name = source["name"].as_str().ok_or("Invalid source desktop")?;
    let target_name = target["name"]
        .as_str()
        .ok_or("Invalid destination desktop")?;
    let target_output = target["output"]
        .as_str()
        .ok_or("Invalid destination display")?;
    let occupants = occupants(model, source_name)?;
    for window in &occupants {
        migrate(
            model,
            data,
            epoch,
            window,
            &target,
            source_name,
            target_name,
            target_output,
        )?;
    }
    Ok(occupants)
}
fn refocus(focused: &Value) -> Result<()> {
    let remaining = run(&["-t", "get_workspaces"])?;
    if remaining.as_array().is_some_and(|rows| {
        rows.iter()
            .any(|ws| ws["id"] == focused["id"] && ws["name"] == focused["name"])
    }) {
        if let Some(name) = focused["name"].as_str() {
            checked(&format!("workspace {}", json!(name)))?;
        }
    }
    Ok(())
}
