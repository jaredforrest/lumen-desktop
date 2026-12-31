use super::*;

pub(super) fn capabilities(ctx: &mut Context) -> Result<()> {
    wait("actual legacy owned IPC handler ready", || {
        let ui = ctx.ui()?;
        Ok((ui["visible"].is_boolean() && ui["busy"].is_boolean()).then_some(()))
    })?;
    let version = ctx.native("get_version")?;
    let tree = ctx.native("get_tree")?;
    save(
        &ctx.opt.output.join("unsupported-provider-facts.json"),
        &json!({"version":version,"tree":tree}),
    )?;
    ensure(
        version.get("space_transfer_guard").is_none() && tree.get("space_transfer_guard").is_none(),
        "Legacy provider falsely advertised captured transfer",
    )?;
    ensure(
        transfer::snapshot(&tree).is_err(),
        "Legacy tree produced supported capture",
    )?;
    Ok(())
}

pub(super) fn disabled(ctx: &mut Context) -> Result<()> {
    ctx.ipc("open", &[&ctx.captured[1]["id"].to_string()])?;
    wait("actual legacy Overview response", || {
        Ok((ctx.ui()?["visible"] == true && ctx.ui()?["busy"] == false).then_some(()))
    })?;
    let ui = ctx.ui()?;
    let rows = ui["windows"].as_array().ok_or("Legacy rows")?;
    ensure(
        ui["snapshot"].is_null()
            && rows
                .iter()
                .any(|window| window["id"] == ctx.captured[1]["id"])
            && rows.iter().all(|window| window["transfer"].is_null()),
        "Legacy UI offered unsupported native window transfer",
    )?;
    Ok(())
}

pub(super) fn attempt(ctx: &mut Context) -> Result<(std::process::Output, Value, Value, Value)> {
    let before = stable(ctx)?;
    let output = Command::new(&ctx.swaymsg)
        .args(["-r", "lumen_space_transfer 00"])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    let reply: Value = serde_json::from_slice(&output.stdout)?;
    let after = stable(ctx)?;
    save(
        &ctx.opt.output.join("unsupported-command-receipt.json"),
        &json!({"before":before,"after":after,"reply":reply,"exit":output.status.code(),
                "stderr":String::from_utf8_lossy(&output.stderr)}),
    )?;
    Ok((output, reply, before, after))
}

pub(super) fn reject(
    before: &Value,
    output: &std::process::Output,
    reply: &Value,
    after: &Value,
) -> Result<()> {
    ensure(
        output.status.code() == Some(2)
            && reply.as_array().is_some_and(|rows| {
                rows.len() == 1
                    && rows[0]["success"] == false
                    && rows[0]["error"].as_str().is_some_and(|error| {
                        error.contains("Unknown/invalid command")
                            && !error.contains("LST_REJECTED:")
                    })
            }),
        "Unsupported native handler was present or returned an unexpected error",
    )?;
    ensure(
        *after == *before,
        "Unsupported command mutated native state",
    )?;
    Ok(())
}
