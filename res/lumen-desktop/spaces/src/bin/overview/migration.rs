use super::{Policy, Result, Value, check_epoch, checked, json, run, snapshot};
pub(super) struct Migration<'a> {
    pub(super) target: &'a Value,
    pub(super) source_name: &'a str,
    pub(super) target_name: &'a str,
    pub(super) target_output: &'a str,
}
pub(super) fn migrate(
    model: &Policy,
    data: &Value,
    epoch: &str,
    window: &Value,
    migration: &Migration<'_>,
) -> Result<()> {
    let Migration {
        target,
        source_name,
        target_name,
        target_output,
    } = *migration;
    check_epoch(data, epoch)?;
    let fresh = snapshot(model, true)?;
    let current = fresh["windows"].as_array().and_then(|rows| {
        rows.iter()
            .find(|row| row["id"] == window["id"] && row["pid"] == window["pid"])
    });
    let Some(current) = current else {
        return Ok(());
    };
    let belongs = current["workspace"] == source_name;
    let saved = current["restores"]
        .as_array()
        .is_some_and(|names| names.iter().any(|name| name == source_name));
    if !belongs && !saved {
        return Ok(());
    }
    check_output(target)?;
    let id = window["id"].as_u64().ok_or("Invalid window identity")?;
    if saved {
        checked(&format!(
            "[con_id={id}] lumen_window rehome {} {} {}",
            json!(source_name),
            json!(target_name),
            json!(target_output)
        ))?;
    }
    if belongs {
        checked(&format!(
            "[con_id={id}] move container to workspace {}",
            json!(target_name)
        ))?;
        checked(&format!(
            "[con_id={id}] move workspace to output {}",
            json!(target_output)
        ))?;
    }
    Ok(())
}
fn check_output(target: &Value) -> Result<()> {
    let outputs = run(&["-t", "get_outputs"])?;
    if !outputs.as_array().is_some_and(|rows| {
        rows.iter().any(|output| {
            Policy::display(output).ok().as_deref() == target["outputId"].as_str()
                && output["active"] == true
        })
    }) {
        return Err("The destination display disconnected; desktop retained".into());
    }
    Ok(())
}
