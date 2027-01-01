use super::*;
#[derive(Clone, Copy)]
pub(super) struct Profile<'a> {
    pub style: &'a str,
    pub dark: bool,
    pub scale: f64,
}
#[derive(Clone, Copy)]
pub(super) struct Layout<'a> {
    pub box_: &'a Value,
    pub client: &'a Value,
    pub profile: Profile<'a>,
}
#[derive(Clone, Copy)]
pub(super) struct Capture<'a> {
    pub f: &'a Fixture,
    pub path: &'a Path,
    pub image: &'a Image,
}
pub(super) fn grid_painted(
    f: &Fixture,
    path: &Path,
    items: &[Value],
    layout: Layout<'_>,
) -> Result<Option<Vec<Value>>> {
    f.call("grim", &[path.to_str().ok_or("capture path")?])?;
    let image = Image::load(path)?;
    let state = f.state()?;
    let background = rgb(state["background"].as_str().ok_or("background")?)?;
    let capture = Capture {
        f,
        path,
        image: &image,
    };
    if !presented(capture, layout, background)? {
        return Ok(None);
    }
    let mut records = Vec::new();
    for item in items {
        let Some(record) = sample(capture, layout, item)? else {
            return Ok(None);
        };
        records.push(record);
    }
    Ok(Some(records))
}
pub(super) fn px(v: &Value, key: &str) -> Result<f64> {
    Ok(v[key].as_f64().ok_or("geometry")?)
}
fn presented(
    Capture { f, path, image }: Capture<'_>,
    Layout {
        box_,
        client,
        profile: Profile { scale, .. },
    }: Layout<'_>,
    background: [i32; 3],
) -> Result<bool> {
    let cx = (px(box_, "x")? + px(client, "x")? + px(client, "width")? - 2.0) * scale;
    let cy = (px(box_, "y")? + px(client, "y")? + px(client, "height")? - 2.0) * scale;
    let corner = image.pixel(cx.round() as i32, cy.round() as i32)?;
    if (0..3).any(|i| (corner[i] - background[i]).abs() > 3) {
        write_json(
            &f.opt.output.join("last-paint-mismatch.json"),
            &json!({"reason":"profile background not presented","capture":path.file_name().unwrap().to_string_lossy(),
                    "observed":corner,"expected":background}),
        )?;
        return Ok(false);
    }
    Ok(true)
}
fn sample(capture: Capture<'_>, layout: Layout<'_>, item: &Value) -> Result<Option<Value>> {
    let kind = item["kind"].as_str().ok_or("kind")?;
    let source = item["source"].as_str().ok_or("source")?;
    let desired = item["desired"].as_str().ok_or("desired")?;
    let bounds = geometry(item, layout.client)?;
    let iw = bounds.2;
    variant(kind, source, desired, layout.profile, item)?;
    let (bg, x, y, w, h, pixels) = crop(layout, item, bounds, capture.image)?;
    let count = ink(&pixels, kind, item, bg)?;
    if kind != "symbol" {
        if !matches_sample(capture, desired, item, [x, y, w, h], iw)? {
            return Ok(None);
        }
    }
    if !validate(capture, item, count, kind, [w, h])? {
        return Ok(None);
    }
    Ok(Some(
        json!({"source":source,"desired":desired,"size":iw,"physicalBox":[x,y,w,h],"paintedPixels":count}),
    ))
}
fn geometry(item: &Value, client: &Value) -> Result<(f64, f64, f64, f64)> {
    let ix = px(item, "x")?;
    let iy = px(item, "y")?;
    let iw = px(item, "width")?;
    let ih = px(item, "height")?;
    require(
        ix >= 0.0
            && iy >= 0.0
            && ix + iw <= px(client, "width")?
            && iy + ih <= px(client, "height")?,
        format!("item out of window: {item}"),
    )?;
    Ok((ix, iy, iw, ih))
}
fn variant(
    kind: &str,
    source: &str,
    desired: &str,
    Profile { style, dark, .. }: Profile<'_>,
    item: &Value,
) -> Result<()> {
    if kind == "asset"
        && ["calendar", "notes", "reminders"]
            .iter()
            .any(|name| source.ends_with(&format!("/reference-icons/{name}.svg")))
    {
        let expected = style == "dark" || style == "auto" && dark;
        require(
            desired.contains("/reference-icons/dark/") == expected,
            format!("wrong source variant: {item}"),
        )?;
    }
    Ok(())
}
fn crop(
    Layout {
        box_,
        client,
        profile: Profile { scale, .. },
    }: Layout<'_>,
    item: &Value,
    (ix, iy, iw, ih): (f64, f64, f64, f64),
    image: &Image,
) -> Result<([i32; 3], f64, f64, f64, f64, Vec<[i32; 3]>)> {
    let bg = rgb(item["background"].as_str().ok_or("item background")?)?;
    let x = (px(box_, "x")? + px(client, "x")? + ix) * scale;
    let y = (px(box_, "y")? + px(client, "y")? + iy) * scale;
    let w = iw * scale;
    let h = ih * scale;
    let pixels = image.crop([
        x.round() as i32,
        y.round() as i32,
        (x + w).round() as i32,
        (y + h).round() as i32,
    ])?;
    Ok((bg, x, y, w, h, pixels))
}
