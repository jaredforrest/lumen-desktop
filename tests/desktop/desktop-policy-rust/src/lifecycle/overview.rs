use super::*;
pub(super) fn instrument(ctx: &Context) -> Result<()> {
    let probe = ctx.root.0.join("assets/shell/WindowOverview.qml");
    let source = fs::read_to_string(&probe)?;
    need(
        source.contains("Process {id:worker;stdinEnabled:true")
            && source.contains("stdout:StdioCollector {onStreamFinished:{try{"),
        "Overview worker source changed",
    )?;
    fs::write(&probe,source.replace("Process {id:worker;stdinEnabled:true","Process \
        {id:worker;stdinEnabled:true\n        stderr:StdioCollector \
        {onStreamFinished:console.log(\"WORKER_STDERR:\"+text)}").replace("stdout:StdioCollector \
        {onStreamFinished:{try{","stdout:StdioCollector \
        {onStreamFinished:{console.log(\"WORKER_STDOUT:\"+text);try{"))?;
    Ok(())
}
pub(super) fn open(ctx: &mut Context, first: &Value) -> Result<()> {
    let qml = path(&ctx.qml);
    ctx.launch("quickshell", &["-p", &qml], "overview.log", false)?;
    wait("hidden Overview", || {
        Ok((ctx.ui()?["visible"] == false).then_some(()))
    })?;
    need(
        ctx.ipc("openOverview", &[&first["id"].to_string()])? == "true",
        "Overview did not open",
    )?;
    wait("populated Overview", || Ok(ui_ready(ctx)?.then_some(())))?;
    need(
        ctx.ui()?["error"].as_str().unwrap_or("").is_empty(),
        "Overview reported error",
    )?;
    ctx.picture("overview.png")?;
    ctx.launch("wtype", &["-s", "60000"], "keyboard.log", false)?;
    ctx.pointer_start()?;
    // Attach the virtual pointer before setting the first drag origin.
    ctx.pointer_command("m 0 0")?;
    wait("Overview virtual pointer", || {
        let seats = ctx.sway(&["-t", "get_seats"])?;
        Ok(seats
            .as_array()
            .is_some_and(|rows| {
                rows.iter().any(|seat| {
                    seat["capabilities"]
                        .as_i64()
                        .is_some_and(|bits| bits & 1 != 0)
                })
            })
            .then_some(()))
    })?;
    Ok(())
}
pub(super) fn names(ctx: &Context, output: &Value) -> Result<(Vec<Value>, String, String)> {
    let original_order = order(ctx, &output)?;
    let first_id = original_order
        .first()
        .ok_or("Missing first desktop")?
        .clone();
    let last_id = original_order.last().ok_or("Missing last desktop")?.clone();
    let first_name = format!(
        "desktop-{}",
        first_id.as_str().ok_or("First logical ID is not text")?
    );
    let last_name = format!(
        "desktop-{}",
        last_id.as_str().ok_or("Last logical ID is not text")?
    );
    Ok((original_order, first_name, last_name))
}
pub(super) fn create(ctx: &mut Context) -> Result<usize> {
    let count = ctx.status()?["workspaces"]
        .as_array()
        .ok_or("Missing workspaces")?
        .len();
    need(
        ctx.ipc("click", &["Create desktop"])? == "true",
        "Create desktop control missing",
    )?;
    wait("new durable desktop", || {
        Ok(ctx.status()?["workspaces"]
            .as_array()
            .is_some_and(|rows| rows.len() == count + 1)
            .then_some(()))
    })?;
    Ok(count)
}
pub(super) fn cancel(ctx: &mut Context, count: usize) -> Result<()> {
    wait("create UI idle", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    ctx.ipc("refreshOverview", &[])?;
    wait("refresh UI idle", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    need(
        ctx.ipc("click", &["Remove desktop"])? == "true",
        "Remove desktop control missing",
    )?;
    ctx.key(&["-k", "Escape"])?;
    need(
        ctx.status()?["workspaces"]
            .as_array()
            .is_some_and(|rows| rows.len() == count + 1),
        "Cancel removed desktop",
    )?;
    Ok(())
}

pub(super) fn expand(ctx: &mut Context) -> Result<()> {
    if ctx.ui()?["managementExpanded"] != true {
        ctx.move_pointer(point(ctx, "overview-management-toggle", 0.5)?)?;
        ctx.press()?;
        ctx.release()?;
        wait("desktop management controls", || {
            Ok((ctx.ui()?["managementExpanded"] == true).then_some(()))
        })?;
    }
    Ok(())
}
