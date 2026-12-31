use super::*;
pub(super) fn start(ctx: &mut Context) -> Result<Value> {
    let grouped = ctx.foot("membership-grouped", "grouped")?;
    let groups = ctx.tree()?["window_groups"].clone();
    ctx.checked(&format!("lumen_window groups {} on", groups["revision"]))?;
    wait("grouped member", || {
        let state = ctx.tree()?;
        Ok(state["window_groups"]["groups"]
            .as_array()
            .is_some_and(|rows| includes(rows, &grouped))
            .then_some(()))
    })?;
    Ok(grouped)
}
pub(super) fn reject(ctx: &mut Context, grouped: Value) -> Result<()> {
    let before = ctx.status()?["assignments"]
        .get("wayland:membership-grouped")
        .cloned();
    let state = ctx.status()?;
    let rejected=ctx.request("assign",json!({"id":grouped["id"],"pid":grouped["pid"],"kind":"all",
                "sessionEpoch":state["sessionEpoch"]}))?;
    need(
        rejected["error"].as_str().unwrap_or("").contains("groups")
            && ctx.status()?["assignments"]
                .get("wayland:membership-grouped")
                .cloned()
                == before
            && native_id(ctx, &grouped["id"])?["sticky"] == false,
        "Grouped assignment was not atomic",
    )?;
    Ok(())
}
pub(super) fn disable(ctx: &mut Context) -> Result<()> {
    let groups = ctx.tree()?["window_groups"].clone();
    ctx.checked(&format!("lumen_window groups {} off", groups["revision"]))?;
    Ok(())
}
