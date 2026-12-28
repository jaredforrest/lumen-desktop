//! Pointer resizing at observed native frame edges and corners on three output scales.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Frame {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
}
#[derive(Clone, Copy, Debug)]
struct Edges {
    left: i64,
    right: i64,
    top: i64,
    bottom: i64,
}
fn frame(node: &Value) -> Result<Frame> {
    let rect = &node["rect"];
    let deco = &node["deco_rect"];
    let d = number(&deco["height"])?;
    need(
        number(&node["current_border_width"])? > 0 && d > 0,
        format!("Native frame absent: {node}"),
    )?;
    Ok(Frame {
        x: number(&rect["x"])?,
        y: number(&rect["y"])? - d,
        width: number(&rect["width"])?,
        height: number(&rect["height"])? + d,
    })
}
fn edges(f: Frame) -> Edges {
    Edges {
        left: f.x,
        right: f.x + f.width,
        top: f.y,
        bottom: f.y + f.height,
    }
}
fn state(path: &Path) -> Result<Value> {
    load(path)
}
fn node(ctx: &Context, id: &Value) -> Result<Value> {
    ctx.find(id)?
        .ok_or_else(|| fail(format!("Native container missing {id}")))
}
fn mapped(ctx: &Context, pid: u32) -> Result<Option<Value>> {
    Ok(find_node(&ctx.tree()?, |row| {
        row["pid"] == pid
            && row["app_id"].as_str().is_some_and(|v| !v.is_empty())
            && row["deco_rect"]["height"].as_i64().is_some_and(|v| v > 0)
    }))
}
fn configured(ctx: &Context, id: &Value, path: &Path) -> Result<Option<Value>> {
    let Some(row) = ctx.find(id)? else {
        return Ok(None);
    };
    let current = state(path)?;
    Ok((current["width"] == row["window_rect"]["width"]
        && current["height"] == row["window_rect"]["height"])
        .then_some(row))
}
fn ack(ctx: &Context, id: &Value, path: &Path) -> Result<Value> {
    wait("GTK configure acknowledgement", || {
        configured(ctx, id, path)
    })
}
fn move_window(ctx: &Context, id: &Value, x: i64, y: i64, width: i64, height: i64) -> Result<()> {
    let id = number(id)?;
    ctx.checked(&format!("[con_id={id}] resize set width {width} px height {height} px, move absolute position {x} px {y} px"))
}
fn focus(ctx: &Context, id: &Value) -> Result<()> {
    ctx.checked(&format!("[con_id={}] focus", number(id)?))?;
    wait("exact native focus", || {
        Ok((node(ctx, id)?["focused"] == true).then_some(()))
    })
}
fn counts(path: &Path) -> Result<(i64, i64)> {
    let row = state(path)?;
    Ok((number(&row["presses"])?, number(&row["releases"])?))
}
fn sample(node: &Value, h: i64, v: i64) -> Result<(f64, f64)> {
    let f = frame(node)?;
    let e = edges(f);
    let half = number(&node["current_border_width"])? as f64 / 2.0;
    Ok((
        if h < 0 {
            e.left as f64 + half
        } else if h > 0 {
            e.right as f64 - half
        } else {
            (e.left + e.right) as f64 / 2.0
        },
        if v < 0 {
            e.top as f64 + half
        } else if v > 0 {
            e.bottom as f64 - half
        } else {
            (e.top + e.bottom) as f64 / 2.0
        },
    ))
}
fn drag(ctx: &mut Context, x: f64, y: f64, dx: i64, dy: i64, rapid: bool) -> Result<()> {
    ctx.move_pointer((x, y))?;
    ctx.press()?;
    if rapid {
        ctx.pointer_command(&format!("m {} {}", dx as f64 / 2.0, dy as f64 / 2.0))?;
        ctx.pointer_command(&format!("m {} {}", dx as f64 / 2.0, dy as f64 / 2.0))?;
    } else {
        ctx.pointer_command(&format!("m {dx} {dy}"))?;
    }
    ctx.release()
}
fn captured(node: &Value) -> Value {
    json!({"id":node["id"],"pid":node["pid"],"appId":node["app_id"],
    "rect":node["rect"],"deco":node["deco_rect"],"window":node["window_rect"]})
}
fn still(before: Edges, after: Edges, h: i64, v: i64) -> bool {
    let horizontal = if h < 0 {
        (after.right - before.right).abs() <= 1
    } else if h > 0 {
        (after.left - before.left).abs() <= 1
    } else {
        (after.left - before.left).abs() <= 1 && (after.right - before.right).abs() <= 1
    };
    let vertical = if v < 0 {
        (after.bottom - before.bottom).abs() <= 1
    } else if v > 0 {
        (after.top - before.top).abs() <= 1
    } else {
        (after.top - before.top).abs() <= 1 && (after.bottom - before.bottom).abs() <= 1
    };
    horizontal && vertical
}

mod borders;
mod clients;
mod content;
use clients::Pair;
pub fn run(ctx: &mut Context, rapid: bool) -> Result<()> {
    let pair = clients::start(ctx)?;
    let directions = [
        ("left", -1, 0),
        ("right", 1, 0),
        ("top", 0, -1),
        ("bottom", 0, 1),
        ("top-left", -1, -1),
        ("top-right", 1, -1),
        ("bottom-left", -1, 1),
        ("bottom-right", 1, 1),
    ];
    let mut checks = Vec::new();
    let mut receipts = Vec::new();
    for (output, scale) in [
        ("HEADLESS-1", 1.0),
        ("HEADLESS-2", 1.5),
        ("HEADLESS-2", 2.0),
    ] {
        let origin = clients::scale(ctx, &pair, output, scale)?;
        for (label, h, v) in directions {
            receipts.push(borders::resize(
                ctx,
                &pair,
                origin,
                (label, h, v),
                output,
                scale,
                rapid,
            )?);
            checks.push(format!("{output} scale{scale}: exact {label} frame resize with stationary opposite edges and no input leak"));
        }
        let target_node = content::click(ctx, &pair, origin)?;
        checks.push(format!(
            "{output} scale{scale}: content click reaches GTK target without resize"
        ));
        content::covered(ctx, &pair, &target_node, rapid)?;
        checks.push(format!(
            "{output} scale{scale}: topmost neighbor owns covered target edge"
        ));
        content::minimum(ctx, &pair, origin, rapid)?;
        checks.push(format!(
            "{output} scale{scale}: corner shrink preserves client minimum"
        ));
        ctx.picture(&format!("scale-{scale}.png"))?;
    }
    if rapid {
        content::client_resize(ctx, &pair)?;
        checks.push("Later client-authored resize remains operable".into());
    }
    save(&ctx.opt.output.join("receipts.json"), &json!(receipts))?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks,"effects":ctx.opt.effects,
        "inputMode":if rapid {"two-motion-rapid-release"} else {"single-motion"},
        "scope":"Observed native two-pixel border centres at three output scales"}),
    )?;
    println!("PASS resize hit targets: {} checks", checks.len());
    Ok(())
}
