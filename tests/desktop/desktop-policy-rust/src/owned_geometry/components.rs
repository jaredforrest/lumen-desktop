use super::*;
fn check_footer(state: &Value, legacy: bool, kind: &str) -> Result<()> {
    let footer = &state["footer"];
    need(
        (!legacy || footer["height"].as_f64().is_some_and(|h| h > 0.0))
            && footer["viewports"].as_array().is_some_and(|rows| {
                rows.iter().all(|row| {
                    row["bottom"].as_f64().unwrap_or(f64::INFINITY)
                        <= footer["y"].as_f64().unwrap_or(f64::NEG_INFINITY)
                })
            }),
        format!("Production {kind} placement status overlaps content: {state}"),
    )?;
    Ok(())
}
pub fn components(ctx: &mut Context, legacy: bool) -> Result<()> {
    configure(ctx)?;
    let mut checks = Vec::new();
    for kind in ["Settings", "Calendar"] {
        ctx.vars.insert("OWNED_FIXTURE_KIND".into(), kind.into());
        let index = ctx.launch(
            "quickshell",
            &["-p", &path(&ctx.qml)],
            &format!("owned-component-{kind}.log"),
            false,
        )?;
        let state = wait("production owned component fit", || {
            let value = ui(ctx)?;
            Ok((value["fit"]["completed"].as_i64().is_some_and(|n| n > 0)
                && value["fit"]["busy"] == false)
                .then_some(value))
        })?;
        need(
            state["fit"]["error"] == "",
            format!("Production {kind} fit failed: {state}"),
        )?;
        need(
            state["fit"]["persistenceSupported"] == !legacy,
            format!("Production {kind} exposed wrong native capability: {state}"),
        )?;
        if legacy {
            need(
                state["fit"]["persistenceStatus"]
                    .as_str()
                    .is_some_and(|text| text.contains("updated compositor")),
                format!("Production {kind} did not disclose unavailable persistence: {state}"),
            )?;
        }
        check_footer(&state, legacy, kind)?;
        checks.push(format!(
            "Production {kind} component fits with correct capability and visible status footer"
        ));
        ctx.children[index].stop(libc::SIGTERM)?;
    }
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"legacy":legacy,"checks":checks}),
    )?;
    Ok(())
}
