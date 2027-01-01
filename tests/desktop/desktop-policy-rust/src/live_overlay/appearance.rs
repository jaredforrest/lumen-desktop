mod theme;
use super::counts;
use super::*;
#[derive(Clone, Copy)]
struct Step<'a> {
    family: &'a str,
    step: usize,
    mode: &'a str,
    reduced: bool,
}
fn geometry_unchanged(
    ctx: &Context,
    Step {
        family,
        step,
        mode,
        reduced,
    }: Step<'_>,
    initial: &Value,
    geometry: &[(Value, Value)],
    row: &Value,
) -> Result<()> {
    need(
        row["visible"] == true
            && row["body"] == initial["body"]
            && row["width"] == initial["width"]
            && row["height"] == initial["height"],
        "Appearance update changed overlay geometry",
    )?;
    let current_geometry = row["texts"]
        .as_array()
        .ok_or("Missing overlay texts")?
        .iter()
        .map(|item| (item["text"].clone(), item["rect"].clone()))
        .collect::<Vec<_>>();
    let expected = theme::expected_geometry(family, initial, mode, geometry)?;
    if current_geometry != expected {
        save(
            &ctx.opt.output.join("geometry-failure.json"),
            &json!({"family":family,"step":step,"mode":mode,"reduced":reduced,"initial":geometry,"expected":expected,
                    "current":current_geometry,"state":row}),
        )?;
        return Err(fail("Appearance update moved overlay text"));
    }
    Ok(())
}
fn selection(ctx: &Context, family: &str, row: &Value, identity: Option<i64>) -> Result<()> {
    if family == "switcher" {
        need(row["selected"] == 1, "Appearance lost switcher selection")?;
    } else {
        need(row["targetFocus"] == true, "Appearance lost overlay focus")?;
        if family == "launcher" || family == "overview" {
            need(row["query"] == "First", "Appearance lost search query")?;
        }
    }
    if let Some(id) = identity {
        need(
            find_node(&ctx.tree()?, |node| {
                node["id"] == id && node["visible"] == true
            })
            .is_some(),
            "Appearance recreated Overview window",
        )?;
    }
    Ok(())
}
fn colors(ctx: &Context, palette: &Value, row: &Value, mode: &str, reduced: bool) -> Result<()> {
    let other = if mode == "light" { "dark" } else { "light" };
    let fresh_text = [
        palette[mode]["text"].clone(),
        palette[mode]["muted"].clone(),
    ];
    let stale_text = [
        palette[other]["text"].clone(),
        palette[other]["muted"].clone(),
    ];
    need(
        row["texts"]
            .as_array()
            .ok_or("Missing overlay texts")?
            .iter()
            .all(|item| {
                !stale_text.contains(&item["color"]) || fresh_text.contains(&item["color"])
            }),
        "Stale overlay text color",
    )?;
    if reduced || !ctx.opt.effects {
        need(
            row["rectangles"]
                .as_array()
                .ok_or("Missing overlay materials")?
                .iter()
                .all(|item| {
                    item["alpha"]
                        .as_f64()
                        .is_some_and(|alpha| alpha >= 0.999 || alpha == 0.0)
                }),
            "Unexpected translucent material",
        )?;
    }
    Ok(())
}
fn picture(
    ctx: &Context,
    Step {
        family,
        step,
        mode,
        reduced,
    }: Step<'_>,
    palette: &Value,
) -> Result<(String, Vec<usize>)> {
    let other = if mode == "light" { "dark" } else { "light" };
    let capture = format!("overlay-{family}-{step}.png");
    ctx.picture(&capture)?;
    let fresh = color(&palette[mode]["background"])?;
    let stale = color(&palette[other]["background"])?;
    let ink = color(&palette[mode]["text"])?;
    let pixels = counts(ctx, &ctx.opt.output.join(&capture), &[fresh, stale, ink])?;
    need(
        pixels[0] > 500 && pixels[1] < 500 && pixels[2] > 20,
        format!("Overlay palette not painted: {family} {mode} {reduced}: {pixels:?}"),
    )?;
    Ok((capture, pixels))
}
pub(super) fn check(
    ctx: &Context,
    family: &str,
    palette: &Value,
    checks: &mut Vec<Value>,
) -> Result<()> {
    let initial = state(ctx)?;
    let identity = if family == "overview" {
        Some(wait("native Overview window", || {
            Ok(find_node(&ctx.tree()?, |node| {
                node["name"] == "Window Overview" && node["visible"] == true
            })
            .and_then(|node| node["id"].as_i64()))
        })?)
    } else {
        None
    };
    let geometry = initial["texts"]
        .as_array()
        .ok_or("Missing overlay texts")?
        .iter()
        .map(|row| (row["text"].clone(), row["rect"].clone()))
        .collect::<Vec<_>>();
    for (step, (mode, reduced)) in [
        ("light", false),
        ("dark", false),
        ("dark", true),
        ("light", true),
        ("light", false),
    ]
    .into_iter()
    .enumerate()
    {
        configure(ctx, palette, mode, reduced)?;
        let row = state(ctx)?;
        let sample = Step {
            family,
            step,
            mode,
            reduced,
        };
        geometry_unchanged(ctx, sample, &initial, &geometry, &row)?;
        selection(ctx, family, &row, identity)?;
        colors(ctx, palette, &row, mode, reduced)?;
        let (capture, pixels) = picture(ctx, sample, palette)?;
        checks.push(json!({"family":family,"mode":mode,"reduced":reduced,"state":row,"capture":capture,"pixels":pixels,
                    "nativeId":identity}));
    }
    Ok(())
}
fn configure(ctx: &Context, palette: &Value, mode: &str, reduced: bool) -> Result<()> {
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette[mode],
                "preferences":{"mode":mode,"reduceMotion":true,"reduceTransparency":reduced},
                "searchPreferences":{"disabledProviders":["files","clipboard"]}}),
    )?;
    wait("live overlay appearance", || {
        Ok(
            (state(ctx)?["dark"] == (mode == "dark") && state(ctx)?["reduced"] == reduced)
                .then_some(()),
        )
    })?;
    Ok(())
}
