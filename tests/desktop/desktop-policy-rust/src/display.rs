use super::*;

fn status(ctx: &Context) -> Result<Value> {
    let value: Value = serde_json::from_str(&ctx.call("lumen-spaces", &["status"])?)?;
    need(
        value["displaySpaces"]["error"]
            .as_str()
            .unwrap_or("")
            .is_empty(),
        format!("Display policy was not applied: {}", value["displaySpaces"]),
    )?;
    Ok(value)
}
fn visible(ctx: &Context) -> Result<BTreeMap<String, String>> {
    Ok(ctx
        .sway(&["-t", "get_workspaces"])?
        .as_array()
        .ok_or("No workspaces")?
        .iter()
        .filter(|row| row["visible"] == true)
        .filter_map(|row| {
            Some((
                row["output"].as_str()?.to_owned(),
                row["name"].as_str()?.to_owned(),
            ))
        })
        .collect())
}
fn hex(value: &Value) -> String {
    value
        .to_string()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
fn configure(ctx: &Context, settings: &Path, value: &Value) -> Result<Value> {
    save(settings, value)?;
    status(ctx)
}
fn policy(ctx: &Context) -> Result<Value> {
    load(&ctx.root.0.join("XDG_STATE_HOME/lumen-desktop/spaces.json"))
}
fn workspace(ctx: &mut Context, name: &str, output: &str) -> Result<Value> {
    ctx.checked(&format!(
        "focus output {output}; workspace {}; move workspace to output {output}",
        json!(name)
    ))?;
    ctx.foot(&format!("display-{name}"), name)
}
mod cohorts;
mod groups;
mod pairs;
fn couple(ctx: &mut Context, settings: &Path, first: &Value) -> Result<Value> {
    let first_state = status(ctx)?;
    need(
        first_state["displaySpaces"]["applied"] == true
            && first_state["displaySpaces"]["separateDisplays"] == true,
        "Default independent display policy was not registered",
    )?;
    ctx.checked(&format!("[con_id={}] focus", first["id"]))?;
    need(
        visible(ctx)?["HEADLESS-2"] == "other",
        "Independent focus changed the other output",
    )?;
    let initial = visible(ctx)?;
    let coupled = configure(
        ctx,
        &settings,
        &json!({"spaces":{"separateDisplays":false}}),
    )?;
    need(
        coupled["displaySpaces"]["coupled"] == true
            && coupled["displaySpaces"]["primary"] == "HEADLESS-1",
        "Coupled policy chose the wrong main",
    )?;
    need(
        visible(ctx)? == initial,
        "Coupling changed the visible composition",
    )?;
    Ok(coupled)
}
fn disconnect(ctx: &Context, settings: &Path, coupled: &Value) -> Result<()> {
    let before_ids: BTreeSet<String> = coupled["desktops"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let desired = json!({"spaces":{"separateDisplays":false,
        "primaryDisplay":{"kind":"connector","name":"HEADLESS-2"}}});
    need(
        configure(ctx, &settings, &desired)?["displaySpaces"]["primary"] == "HEADLESS-2",
        "Explicit main was not selected",
    )?;
    ctx.checked("output HEADLESS-2 disable")?;
    let loss = status(ctx)?;
    need(
        loss["displaySpaces"]["applied"] == true
            && loss["displaySpaces"]["fallback"] == true
            && loss["displaySpaces"]["primary"] == "HEADLESS-1",
        "Output-loss fallback failed",
    )?;
    need(
        before_ids
            .iter()
            .all(|key| loss["desktops"].get(key).is_some()),
        "Output loss retired a logical desktop",
    )?;
    Ok(())
}
fn reconnect(ctx: &Context, settings: &Path) -> Result<()> {
    ctx.checked("output HEADLESS-2 enable")?;
    let restored = status(ctx)?;
    need(
        restored["displaySpaces"]["primary"] == "HEADLESS-2"
            && restored["displaySpaces"]["fallback"] == false,
        "Preferred main did not return",
    )?;
    let independent = configure(ctx, &settings, &json!({}))?;
    need(
        independent["displaySpaces"]["separateDisplays"] == true,
        "Independent mode did not return",
    )?;
    Ok(())
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let settings = ctx.root.0.join("settings.json");
    save(&settings, &json!({}))?;
    ctx.vars
        .insert("LUMEN_NIX_SETTINGS_ACTIVE".into(), path(&settings));
    let first = workspace(ctx, "first", "HEADLESS-1")?;
    let second = workspace(ctx, "second", "HEADLESS-1")?;
    let other = workspace(ctx, "other", "HEADLESS-2")?;
    let coupled = couple(ctx, &settings, &first)?;
    cohorts::activate(ctx, &coupled, &second)?;
    disconnect(ctx, &settings, &coupled)?;
    reconnect(ctx, &settings)?;
    verify_clients(ctx, [&first, &second, &other])?;
    pairs::coupled(ctx, &settings)?;
    let pair = pairs::primary(ctx)?;
    pairs::leave(ctx, pair)?;
    groups::check(ctx, &settings)?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":[
        "Independent focus and coupled visible composition",
        "Native cohort focus and captured activation",
        "Stale generation and mismatched member reject without visibility change",
        "Output loss and reconnect preserve logical identities and preferred main",
        "Returning to independent mode preserves clients",
        "Secondary pair survives coupling while new secondary pairs refuse; primary pairs remain usable",
        "Existing groups suspend in coupled mode and retain identities on return to independent displays"]}),
    )?;
    Ok(())
}

fn verify_clients(ctx: &Context, clients: [&Value; 3]) -> Result<()> {
    for client in clients {
        need(
            ctx.find(&client["id"])?.is_some(),
            "A client disappeared after display policy transitions",
        )?;
    }
    Ok(())
}
