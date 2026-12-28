use super::*;
pub(super) fn documents(ctx: &mut Context) -> Result<([Value; 2], [Value; 2])> {
    let (_, first) = open(ctx, "Document One")?;
    let (_, second) = open(ctx, "Document Two")?;
    let ids = [first["id"].clone(), second["id"].clone()];
    for (index, id) in ids.iter().enumerate() {
        ctx.checked(&format!(
            "[con_id={id}] move absolute position {} px {} px, resize set width {} px height {} px",
            100 + index * 500,
            120 + index * 100,
            400 + index * 20,
            260 + index * 20
        ))?;
    }
    let before = [
        settled(ctx, &ids[0])?["rect"].clone(),
        settled(ctx, &ids[1])?["rect"].clone(),
    ];
    for id in &ids {
        click(ctx, id, 1)?;
        wait("independent native minimize", || {
            Ok(native(ctx, id)?.filter(|node| node["lumen_state"]["minimised"] == true))
        })?;
    }
    Ok((ids, before))
}
pub(super) fn launch_dock(ctx: &mut Context) -> Result<PathBuf> {
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["dark"],
        "preferences":{"dockMagnification":false,"reduceMotion":true}}),
    )?;
    let dock_qml = ctx.root.0.join("dock.qml");
    fs::write(&dock_qml, include_str!("../../window_controls_dock.qml"))?;
    ctx.launch("quickshell", &["-p", &path(&dock_qml)], "dock.log", false)?;
    wait("two minimized Dock rows", || {
        Ok(dock_state(ctx, &dock_qml).ok().filter(|value| {
            value["windows"].as_array().is_some_and(|rows| {
                rows.len() == 2 && rows.iter().all(|row| row["minimized"] == true)
            })
        }))
    })?;
    Ok(dock_qml)
}
fn select(ctx: &Context, dock_qml: &Path, id: &Value, ids: &[Value; 2], title: &str) -> Result<()> {
    dock_open(ctx, dock_qml)?;
    wait("Dock context opened", || {
        Ok((dock_state(ctx, dock_qml)?["open"] == true).then_some(()))
    })?;
    ctx.key(&["-k", "Down"])?;
    ctx.key(&["-k", "Down"])?;
    if *id == ids[1] {
        ctx.key(&["-k", "Down"])?;
    }
    wait("captured minimized Dock row", || {
        Ok(
            (dock_state(ctx, dock_qml)?["selected"] == format!("Minimized — {title}"))
                .then_some(()),
        )
    })?;
    ctx.key(&["-k", "Return"])?;
    Ok(())
}
pub(super) fn restore(
    ctx: &Context,
    dock_qml: &Path,
    ids: &[Value; 2],
    before: &[Value; 2],
) -> Result<()> {
    for id in ids.iter().rev() {
        let title = if *id == ids[0] {
            "Document One"
        } else {
            "Document Two"
        };
        select(ctx, dock_qml, id, ids, title)?;
        wait("exact Dock restoration", || {
            Ok(native(ctx, id)?.filter(|node| {
                node["lumen_state"]["minimised"] == false && node["focused"] == true
            }))
        })?;
        let row = native(ctx, id)?.ok_or("Restored document disappeared")?;
        let original = if *id == ids[0] {
            &before[0]
        } else {
            &before[1]
        };
        need(
            row["rect"] == *original && row["name"] == title,
            "Dock restored wrong window identity or geometry",
        )?;
    }
    need(
        dock_state(ctx, dock_qml)?["focuses"] == json!(["Document Two", "Document One"]),
        "Dock focus order changed",
    )?;
    Ok(())
}
