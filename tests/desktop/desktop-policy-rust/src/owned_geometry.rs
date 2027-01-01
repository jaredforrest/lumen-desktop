use super::*;

fn ui(ctx: &Context) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.ipc("status", &[])?)?)
}
fn node(ctx: &Context, title: &str, pid: u32) -> Result<Option<Value>> {
    Ok(find_node(&ctx.tree()?, |row| {
        row["name"] == title && row["pid"] == pid
    }))
}
fn open(ctx: &mut Context, kind: &str) -> Result<(usize, Value, Value)> {
    ctx.vars.insert("OWNED_FIXTURE_KIND".into(), kind.into());
    let index = ctx.launch(
        "quickshell",
        &["-p", &path(&ctx.qml)],
        &format!("owned-{kind}.log"),
        false,
    )?;
    let title = window_title(kind);
    let pid = ctx.children[index].0.id();
    let native = wait("owned native window", || node(ctx, title, pid))?;
    let ready = wait("owned geometry fit", || {
        let value = ui(ctx)?;
        Ok(
            (value["completed"].as_i64().is_some_and(|n| n > 0) && value["busy"] == false)
                .then_some(value),
        )
    })?;
    need(
        ready["error"] == "",
        format!("Owned geometry fit failed: {ready}"),
    )?;
    Ok((index, native, ready))
}
fn placement(ctx: &Context, key: &str) -> Result<Option<Value>> {
    let path = ctx
        .root
        .0
        .join("XDG_STATE_HOME/lumen-desktop/owned-geometry/placements.json");
    if !path.exists() {
        return Ok(None);
    }
    Ok(load(&path)?["owners"].get(key).cloned())
}
mod persistence;
use persistence::*;
fn legacy_window(ctx: &mut Context, key: &str, native: &Value, ready: &Value) -> Result<()> {
    need(
        ready["persistenceSupported"] == false
            && ready["persistenceStatus"]
                .as_str()
                .is_some_and(|status| status.contains("updated compositor")),
        format!("Legacy persistence was not explicitly unavailable: {ready}"),
    )?;
    need(
        placement(ctx, key)?.is_none(),
        "Legacy compositor wrote a placement",
    )?;
    let completed = ready["completed"].as_i64().unwrap();
    ctx.checked(&format!(
        "[con_id={}] move container to output HEADLESS-2",
        native["id"]
    ))?;
    wait("legacy output refit", || {
        let value = ui(ctx)?;
        Ok((value["completed"]
            .as_i64()
            .is_some_and(|number| number > completed)
            && value["busy"] == false)
            .then_some(()))
    })?;
    need(
        placement(ctx, key)?.is_none(),
        "Legacy output refit wrote a placement",
    )?;
    Ok(())
}
mod components;
pub use components::components;
fn configure(ctx: &Context) -> Result<()> {
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["dark"],
        "preferences":{"reduceMotion":true},"windowsPreferences":{"rememberOwnedGeometry":true}}),
    )?;
    ctx.checked("lumen_window margins disable; focus output HEADLESS-1")?;
    Ok(())
}
pub fn run(ctx: &mut Context, legacy: bool) -> Result<()> {
    configure(ctx)?;
    if !legacy {
        ctx.pointer_start()?;
    }
    let mut checks = Vec::new();
    for (kind, key) in [("Settings", "settings.main"), ("Calendar", "calendar.main")] {
        let (index, native, ready) = open(ctx, kind)?;
        let title = window_title(kind);
        let pid = ctx.children[index].0.id();
        if legacy {
            legacy_window(ctx, key, &native, &ready)?;
            checks.push(format!(
                "{kind} exposes unsupported persistence but remains usable"
            ));
            ctx.children[index].stop(libc::SIGTERM)?;
            wait("retired native window", || {
                Ok(node(ctx, title, pid)?.is_none().then_some(()))
            })?;
            ctx.checked("focus output HEADLESS-1")?;
            continue;
        }
        persist(ctx, Window { kind, key, title }, index, &native, &ready)?;
        checks.push(
            format!("{kind} placement survives process restart, topology loss, and stale or unsupported identities"));
        ctx.checked("output HEADLESS-2 enable; output HEADLESS-2 resolution 1000x800")?;
        ctx.checked("focus output HEADLESS-1")?;
    }
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"legacy":legacy,"checks":checks}),
    )?;
    Ok(())
}

struct Window<'a> {
    kind: &'a str,
    key: &'a str,
    title: &'a str,
}
fn persist(
    ctx: &mut Context,
    Window { kind, key, title }: Window<'_>,
    index: usize,
    native: &Value,
    ready: &Value,
) -> Result<()> {
    let pid = ctx.children[index].0.id();
    refit(ctx, native, ready)?;
    drag(ctx, title, pid)?;
    let saved = retire(ctx, title, pid, key, index)?;
    let next = restore(ctx, pid, kind, native)?;
    reject_stale(ctx, native, (title, key), &saved, next)?;
    shrink(ctx, key, &saved, next)?;
    fallback(ctx, key, &saved, kind)?;
    reject_invalid(ctx, title, key, saved)?;
    Ok(())
}

fn window_title(kind: &str) -> &'static str {
    if kind == "Settings" {
        "System Settings"
    } else {
        "Calendar"
    }
}
