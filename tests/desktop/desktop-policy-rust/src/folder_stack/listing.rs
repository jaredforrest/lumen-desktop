use super::*;
pub(super) fn empty_folder(ctx: &mut Context, empty: &Path) -> Result<&'static str> {
    let row = show(ctx, empty, "list")?;
    need(
        row["rows"].as_array().is_some_and(|v| v.is_empty()) && row["error"] == "",
        "Empty stack state incorrect",
    )?;
    focus(ctx, "focusFooter", "@footer")?;
    ctx.key(&["-k", "space"])?;
    wait("empty stack opens Files", || {
        let row = state(ctx)?;
        Ok((row["filesVisible"] == true
            && row["filesBusy"] == false
            && row["filesPath"] == path(empty)
            && row["filesRows"].as_array().is_some_and(|v| v.is_empty()))
        .then_some(()))
    })?;
    Ok("Empty stack keyboard footer opens Files with captured directory facts")
}
pub(super) fn mixed(ctx: &mut Context, docs: &Path) -> Result<&'static str> {
    ipc(ctx, "closeFiles", &[])?;
    let row = show(ctx, docs, "list")?;
    let names = row["rows"]
        .as_array()
        .ok_or("No mixed rows")?
        .iter()
        .filter_map(|v| v["name"].as_str())
        .collect::<BTreeSet<_>>();
    let expected = fs::read_dir(docs)?
        .filter_map(|entry| entry.ok().and_then(|v| v.file_name().into_string().ok()))
        .collect::<BTreeSet<_>>();
    need(
        names == expected.iter().map(String::as_str).collect(),
        "Mixed stack rows differ from source",
    )?;
    need(
        row["rows"].as_array().is_some_and(|rows| {
            rows.iter().all(|r| {
                r["facts"]
                    .as_array()
                    .is_some_and(|v| v.len() == 6 && v.iter().all(Value::is_string))
            })
        }),
        "Mixed stack lacks captured source facts",
    )?;
    Ok("Mixed stack publishes lossless captured source versions and list presentation")
}
pub(super) fn sort(ctx: &mut Context, docs: &Path) -> Result<&'static str> {
    focus(ctx, "focusControl", "@sort")?;
    ctx.key(&["-k", "Down"])?;
    wait("keyboard stack sort", || {
        let row = state(ctx)?;
        Ok((row["sort"] == "modified" && row["listing"] == false).then_some(()))
    })?;
    need(
        state(ctx)?["persisted"]
            .as_array()
            .and_then(|v| v.last())
            .is_some_and(|v| v["path"] == path(docs)),
        "Sort persisted wrong folder",
    )?;
    Ok("Keyboard sort persists only captured folder invocation")
}
pub(super) fn presentation(ctx: &mut Context) -> Result<&'static str> {
    focus(ctx, "focusControl", "@presentation")?;
    ctx.key(&["-k", "Down"])?;
    wait("keyboard stack grid", || {
        Ok((state(ctx)?["presentation"] == "grid").then_some(()))
    })?;
    ctx.key(&["-k", "Up"])?;
    wait("keyboard stack list", || {
        Ok((state(ctx)?["presentation"] == "list").then_some(()))
    })?;
    Ok("Keyboard presentation switches list/grid without changing folder ownership")
}
pub(super) fn retire_popup(ctx: &mut Context, docs: &Path, empty: &Path) -> Result<&'static str> {
    let before = state(ctx)?["persisted"]
        .as_array()
        .ok_or("Missing persisted options")?
        .len();
    press(ctx, "@sort")?;
    ctx.release()?;
    wait("stack sort popup", || {
        Ok((state(ctx)?["sortPopup"] == true).then_some(()))
    })?;
    show(ctx, empty, "list")?;
    need(
        state(ctx)?["sortPopup"] == false
            && state(ctx)?["persisted"]
                .as_array()
                .is_some_and(|v| v.len() == before),
        "Sort popup persisted across folders",
    )?;
    show(ctx, docs, "list")?;
    Ok("Sort popup retires on another folder invocation without persisting to new folder")
}
