use super::*;
pub(super) fn file(ctx: &mut Context, alpha: &Path, opened: &Path) -> Result<&'static str> {
    press(ctx, &path(alpha))?;
    ctx.release()?;
    wait("private file handler", || {
        Ok((records(opened)?.len() == 1 && state(ctx)?["visible"] == false).then_some(()))
    })?;
    need(
        records(opened)?[0]["path"] == path(alpha) && records(opened)?[0]["sha256"] == hash(alpha)?,
        "Original file dispatch changed",
    )?;
    Ok("File click reaches private default handler with exact path and original bytes")
}
pub(super) fn replaced(
    ctx: &mut Context,
    alpha: &Path,
    docs: &Path,
    opened: &Path,
) -> Result<&'static str> {
    show(ctx, docs, "list")?;
    press(ctx, &path(alpha))?;
    let old = ctx.root.0.join("old-alpha");
    fs::rename(alpha, &old)?;
    fs::write(alpha, "replacement alpha")?;
    ctx.release()?;
    wait("replaced file rejected", || {
        let row = state(ctx)?;
        Ok(
            (row["error"].as_str().is_some_and(|v| !v.is_empty()) && row["busy"] == false)
                .then_some(()),
        )
    })?;
    need(
        records(opened)?.len() == 1 && state(ctx)?["visible"] == true,
        "Replacement dispatched to handler",
    )?;
    Ok("Filesystem replacement during held press refuses external dispatch")
}
pub(super) fn reload(
    ctx: &mut Context,
    alpha: &Path,
    docs: &Path,
    opened: &Path,
) -> Result<&'static str> {
    show(ctx, docs, "list")?;
    press(ctx, &path(alpha))?;
    ipc(ctx, "reload", &[])?;
    wait("stack reload", || {
        Ok((state(ctx)?["listing"] == false && !state(ctx)?["facts"].is_null()).then_some(()))
    })?;
    ctx.release()?;
    wait("reload action settled", || {
        Ok((state(ctx)?["busy"] == false).then_some(()))
    })?;
    need(
        records(opened)?.len() == 1,
        "Reload transferred held pointer action",
    )?;
    Ok("Reload while pointer held cannot transfer activation to refreshed row")
}
pub(super) fn held(
    ctx: &mut Context,
    alpha: &Path,
    docs: &Path,
    opened: &Path,
) -> Result<&'static str> {
    show(ctx, docs, "list")?;
    press(ctx, &path(alpha))?;
    ctx.key(&["-k", "Down"])?;
    ctx.release()?;
    wait("held file dispatch", || {
        Ok((records(opened)?.len() == 2 && state(ctx)?["busy"] == false).then_some(()))
    })?;
    need(
        records(opened)?[1]["path"] == path(alpha) && records(opened)?[1]["sha256"] == hash(alpha)?,
        "Held file identity changed",
    )?;
    Ok("Pointer press owns file despite keyboard selection move before release")
}
pub(super) fn symlink(
    ctx: &mut Context,
    docs: &Path,
    opened: &Path,
    link: &Path,
) -> Result<&'static str> {
    show(ctx, docs, "list")?;
    press(ctx, &path(link))?;
    ctx.release()?;
    wait("symlink refused", || {
        Ok(
            (state(ctx)?["error"].as_str().is_some_and(|v| !v.is_empty())
                && state(ctx)?["busy"] == false)
                .then_some(()),
        )
    })?;
    need(
        records(opened)?.len() == 2 && fs::symlink_metadata(link)?.file_type().is_symlink(),
        "Symlink action dereferenced",
    )?;
    Ok("Symbolic-link stack action is unsupported without dereference")
}
