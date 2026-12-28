use super::*;

pub(super) fn show(ctx: &mut Context) -> Result<Value> {
    ctx.ipc("showFiles", &[])?;
    let files = wait("actual production Files native surface", || {
        let tree = ctx.native("get_tree")?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all
            .into_iter()
            .find(|n| {
                n["pid"] == ctx.shell_pid
                    && n["name"]
                        .as_str()
                        .is_some_and(|title| title.starts_with("Files — "))
            })
            .cloned())
    })?;
    ensure(
        files["app_id"] == "org.quickshell",
        "Owned Files native classification precondition",
    )?;
    Ok(files)
}

pub(super) fn open(ctx: &mut Context, files: &Value) -> Result<Value> {
    let original_source = ctx.captured[1].clone();
    ctx.captured[1] = files.clone();
    ctx.ipc("open", &[&files["id"].to_string()])?;
    // The newly mapped Files surface owns focus; bring the exact observed
    // Overview surface forward before capturing a user gesture on its card.
    ctx.sway(&format!("[con_id={}] focus", owner(ctx)?["id"]), true)?;
    wait(
        "Overview owns native focus before Files card gesture",
        || {
            Ok(
                (owner(ctx)?["focused"] == true && ctx.ui()?["overviewActive"] == true)
                    .then_some(()),
            )
        },
    )?;
    ready(ctx)?;
    Ok(original_source)
}

pub(super) fn drop(ctx: &mut Context, destination: &Value, files: &Value) -> Result<Value> {
    let files_before = frame(ctx, &files["id"])?;
    let commits = ctx.ui()?["drag"]["commits"]
        .as_u64()
        .ok_or("Commit counter")?;
    crate::desktop_card::begin(ctx, &files["id"])?;
    drop_on(ctx, destination)?;
    wait("actual Files physical transfer", || {
        Ok((location(ctx, &files["id"])?["name"] == "2"
            && ctx.ui()?["drag"]["commits"] == commits + 1)
            .then_some(()))
    })?;
    Ok(files_before)
}

pub(super) fn verify(ctx: &mut Context, files: &Value, files_before: &Value) -> Result<()> {
    let files_after = frame(ctx, &files["id"])?;
    ensure(
        files_after["foreign"] == files_before["foreign"]
            && files_after["pid"] == files_before["pid"]
            && files_after["rect"] == files_before["rect"]
            && owner(ctx)?["focused"] == true,
        "Files transfer changed native identity/frame or Overview focus",
    )?;
    Ok(())
}
