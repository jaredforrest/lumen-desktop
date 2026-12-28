use super::*;
fn start(ctx: &mut Context, settings: &Path, client: &Path) -> Result<Vec<Value>> {
    configure(ctx, &settings, &json!({}))?;
    ctx.launch(&path(&client), &[], "display-relationship-client.log", true)?;
    wait("relationship client", || {
        Ok(find_node(&ctx.tree()?, |row| {
            row["app_id"]
                .as_str()
                .is_some_and(|app| app.starts_with("org.example."))
        })
        .is_some()
        .then_some(()))
    })?;
    let mut groups = ctx.tree()?["window_groups"].clone();
    ctx.checked(&format!("lumen_window groups {} on", groups["revision"]))?;
    groups = ctx.tree()?["window_groups"].clone();
    need(groups["enabled"] == true, "Groups were not enabled")?;
    let ids = groups["groups"]
        .as_array()
        .ok_or("No groups")?
        .iter()
        .map(|row| row["id"].clone())
        .collect::<Vec<_>>();
    need(
        !ids.is_empty(),
        "Relationship client created no native group",
    )?;
    Ok(ids)
}
pub(super) fn check(ctx: &mut Context, settings: &Path) -> Result<()> {
    let client = ctx
        .opt
        .client
        .clone()
        .ok_or("Display scenario requires pinned relationship client")?;

    let ids = start(ctx, settings, &client)?;
    configure(
        ctx,
        &settings,
        &json!({"spaces":{"separateDisplays":false}}),
    )?;
    let groups = ctx.tree()?["window_groups"].clone();
    need(
        groups["enabled"] == true
            && groups["separate_displays"] == false
            && groups["groups"]
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["suspended"] == true))
            && groups["groups"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["id"].clone())
                .collect::<Vec<_>>()
                == ids,
        "Coupling did not suspend existing groups while retaining identities",
    )?;
    configure(ctx, &settings, &json!({}))?;
    let groups = ctx.tree()?["window_groups"].clone();
    need(
        groups["separate_displays"] == true
            && groups["groups"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["id"].clone())
                .collect::<Vec<_>>()
                == ids,
        "Returning to independent displays lost group identities",
    )?;
    ctx.checked(&format!("lumen_window groups {} off", groups["revision"]))?;
    Ok(())
}
