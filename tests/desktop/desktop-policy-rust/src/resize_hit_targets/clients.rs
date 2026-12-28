use super::*;
pub(super) struct Pair {
    pub target_id: Value,
    pub neighbor_id: Value,
    pub target_path: PathBuf,
    pub neighbor_path: PathBuf,
}
pub(super) fn start(ctx: &mut Context) -> Result<Pair> {
    let client = path(
        ctx.opt
            .client
            .as_ref()
            .ok_or("Missing Rust GTK resize client (--client)")?,
    );
    for (key, value) in [
        ("GDK_BACKEND", "wayland"),
        ("GTK_CSD", "0"),
        ("GTK_A11Y", "none"),
        ("NO_AT_BRIDGE", "1"),
    ] {
        ctx.vars.insert(key.into(), value.into());
    }
    ctx.pointer_start()?;
    let target_path = ctx.root.0.join("target.json");
    let neighbor_path = ctx.root.0.join("neighbor.json");
    let target = ctx.launch(
        &client,
        &[
            "org.example.ResizeTarget",
            "Resize target",
            &path(&target_path),
        ],
        "resize-target.log",
        false,
    )?;
    let target_pid = ctx.children[target].0.id();
    let target_node = wait("GTK target mapping", || mapped(ctx, target_pid))?;
    let target_id = target_node["id"].clone();
    let neighbor = ctx.launch(
        &client,
        &[
            "org.example.ResizeNeighbor",
            "Resize neighbor",
            &path(&neighbor_path),
        ],
        "resize-neighbor.log",
        false,
    )?;
    let neighbor_pid = ctx.children[neighbor].0.id();
    let neighbor_node = wait("GTK neighbor mapping", || mapped(ctx, neighbor_pid))?;
    let neighbor_id = neighbor_node["id"].clone();
    Ok(Pair {
        target_id,
        neighbor_id,
        target_path,
        neighbor_path,
    })
}
pub(super) fn scale(ctx: &Context, pair: &Pair, output: &str, scale: f64) -> Result<(i64, i64)> {
    ctx.checked(&format!("output {output} scale {scale}"))?;
    let actual = wait("output scale acknowledgement", || {
        Ok(ctx
            .sway(&["-t", "get_outputs"])?
            .as_array()
            .and_then(|rows| {
                rows.iter()
                    .find(|r| r["name"] == output && r["scale"].as_f64() == Some(scale))
            })
            .cloned())
    })?;
    let ox = number(&actual["rect"]["x"])?;
    let oy = number(&actual["rect"]["y"])?;
    ctx.checked(&format!(
        "[con_id={}] move container to output {output}",
        number(&pair.target_id)?
    ))?;
    ctx.checked(&format!(
        "[con_id={}] move container to output {output}",
        number(&pair.neighbor_id)?
    ))?;
    Ok((ox, oy))
}
