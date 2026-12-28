use super::*;
pub(super) fn app(
    ctx: &mut Context,
    shell: u32,
    identities: &mut BTreeMap<String, Value>,
    title: &str,
    app_id: &str,
) -> Result<()> {
    let args = [
        format!("--app-id={app_id}"),
        format!("--title={title}"),
        "sleep".into(),
        "600".into(),
    ];
    let arg_refs = args.iter().map(String::as_str).collect::<Vec<_>>();
    let proc = ctx.launch(Path::new("foot"), &arg_refs, &format!("{title}.log"))?;
    wait(&format!("window {title}"), || ctx.find(title))?;
    wait(&format!("shell window {title}"), || {
        Ok(status(ctx, shell)?["windows"]
            .as_array()
            .filter(|rows| rows.iter().any(|w| w["title"] == title))
            .map(|_| ()))
    })?;
    let node = ctx.find(title)?.ok_or("New native window missing")?;
    ensure(
        node["pid"] == ctx.procs[proc].0.id(),
        format!("Wrong PID for {title}"),
    )?;
    identities.insert(title.into(), json!([node["id"], node["pid"]]));
    Ok(())
}
pub(super) fn kill_window(ctx: &Context, title: &str) -> Result<()> {
    let node = ctx
        .find(title)?
        .ok_or_else(|| fail(format!("Missing target {title}")))?;
    ctx.named("swaymsg", &[&format!("[con_id={}]", node["id"]), "kill"])?;
    wait(&format!("{title} removed"), || {
        Ok(ctx.find(title)?.is_none().then_some(()))
    })
}
