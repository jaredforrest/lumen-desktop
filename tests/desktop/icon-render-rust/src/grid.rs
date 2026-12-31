use super::*;
pub(super) fn grid_painted(
    f: &Fixture,
    path: &Path,
    items: &[Value],
    box_: &Value,
    client: &Value,
    scale: f64,
    style: &str,
    dark: bool,
) -> Result<Option<Vec<Value>>> {
    f.call("grim", &[path.to_str().ok_or("capture path")?])?;
    let image = Image::load(path)?;
    let state = f.state()?;
    let background = rgb(state["background"].as_str().ok_or("background")?)?;
    if !presented(f, path, box_, client, scale, &image, background)? {
        return Ok(None);
    }
    let mut records = Vec::new();
    for item in items {
        let Some(record) = sample(f, path, box_, client, scale, style, dark, &image, item)? else {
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
    f: &Fixture,
    path: &Path,
    box_: &Value,
    client: &Value,
    scale: f64,
    image: &Image,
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
fn sample(
    f: &Fixture,
    path: &Path,
    box_: &Value,
    client: &Value,
    scale: f64,
    style: &str,
    dark: bool,
    image: &Image,
    item: &Value,
) -> Result<Option<Value>> {
    let kind = item["kind"].as_str().ok_or("kind")?;
    let source = item["source"].as_str().ok_or("source")?;
    let desired = item["desired"].as_str().ok_or("desired")?;
    let (ix, iy, iw, ih) = geometry(&item, &client)?;
    variant(&kind, &source, &desired, &style, dark, &item)?;
    let (bg, x, y, w, h, pixels) = crop(&box_, &client, &item, scale, ix, iy, iw, ih, &image)?;
    let count = ink(&pixels, kind, item, bg)?;
    if kind != "symbol" {
        if !matches_sample(f, path, desired, image, item, x, y, w, h, iw)? {
            return Ok(None);
        }
    }
    if !validate(f, path, item, count, kind, w, h)? {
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
    style: &str,
    dark: bool,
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
    box_: &Value,
    client: &Value,
    item: &Value,
    scale: f64,
    ix: f64,
    iy: f64,
    iw: f64,
    ih: f64,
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
