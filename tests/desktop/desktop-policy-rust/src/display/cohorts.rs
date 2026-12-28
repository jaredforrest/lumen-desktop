use super::*;
fn identity(ctx: &Context, coupled: &Value) -> Result<(Value, BTreeMap<String, String>)> {
    let state = policy(ctx)?;
    let cohorts = state["display_cohorts"]
        .as_array()
        .ok_or("No coupled contexts")?;
    need(
        cohorts.len() >= 2,
        "Second logical cohort was not registered",
    )?;
    let desktops = coupled["desktops"]
        .as_object()
        .ok_or("No logical desktop catalog")?;
    let second_cohort = cohorts
        .iter()
        .find(|cohort| contains_second(cohort, desktops))
        .ok_or("Second cohort was not found")?;
    let expected: BTreeMap<String, String> = second_cohort["members"]
        .as_object()
        .unwrap()
        .values()
        .filter_map(|logical| {
            let item = desktops.get(logical.as_str()?)?;
            Some((
                item["output"].as_str()?.to_owned(),
                item["name"].as_str()?.to_owned(),
            ))
        })
        .collect();
    Ok((second_cohort["id"].clone(), expected))
}
fn contains_second(cohort: &Value, desktops: &serde_json::Map<String, Value>) -> bool {
    cohort["members"].as_object().is_some_and(|members| {
        members.values().any(|logical| {
            logical
                .as_str()
                .and_then(|key| desktops.get(key))
                .is_some_and(|item| item["name"] == "second")
        })
    })
}
fn packet(
    ctx: &Context,
    native: &Value,
    expected: &BTreeMap<String, String>,
    cohort: Value,
) -> Result<Value> {
    let peer = expected.get("HEADLESS-2").ok_or("No peer desktop")?;
    let peer_id = ctx
        .sway(&["-t", "get_workspaces"])?
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == peer.as_str())
        .and_then(|row| row["id"].as_i64())
        .ok_or("No peer workspace identity")?;
    let packet = json!({"session":native["session"],"expectedGeneration":native["generation"],
        "cohort":cohort,"output":"HEADLESS-2","workspace":peer,
        "workspaceId":peer_id.to_string()});
    Ok(packet)
}
fn reject(
    ctx: &Context,
    packet: Value,
    native: &Value,
    expected: BTreeMap<String, String>,
) -> Result<()> {
    let mut stale = packet.clone();
    stale["expectedGeneration"] = json!(
        (native["generation"]
            .as_str()
            .ok_or("No generation")?
            .parse::<u64>()?
            + 1)
        .to_string()
    );
    let stale_command = format!("lumen_window display-spaces activate {}", hex(&stale));
    let rejected = Command::new(&ctx.swaymsg)
        .args(["-r", &stale_command])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    need(
        !rejected.status.success() && visible(ctx)? == expected,
        "Stale activation was not atomic",
    )?;
    let mut mismatched = packet.clone();
    mismatched["workspace"] = json!("wrong captured member");
    let wrong_command = format!("lumen_window display-spaces activate {}", hex(&mismatched));
    let rejected = Command::new(&ctx.swaymsg)
        .args(["-r", &wrong_command])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    need(
        !rejected.status.success() && visible(ctx)? == expected,
        "Mismatched member was not rejected",
    )?;
    Ok(())
}
pub(super) fn activate(ctx: &Context, coupled: &Value, second: &Value) -> Result<()> {
    let (cohort, expected) = identity(ctx, coupled)?;
    ctx.checked(&format!("[con_id={}] focus", second["id"]))?;
    wait("native cohort focus", || {
        Ok((visible(ctx)? == expected).then_some(()))
    })?;
    let native = &ctx.tree()?["display_spaces"];
    let packet = packet(ctx, native, &expected, cohort)?;
    ctx.checked(&format!(
        "lumen_window display-spaces activate {}",
        hex(&packet)
    ))?;
    need(
        visible(ctx)? == expected,
        "Captured activation changed cohort composition",
    )?;
    reject(ctx, packet, native, expected)
}
