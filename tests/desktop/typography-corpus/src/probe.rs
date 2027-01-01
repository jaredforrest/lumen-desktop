use super::*;

pub(super) fn palette(
    mode: &str,
    values: &Environment,
    appearance: &std::path::Path,
) -> Result<Value> {
    let palette_output = command_output(
        appearance,
        &[
            OsStr::new("--resolve-palette"),
            OsStr::new(mode),
            OsStr::new("blue"),
            OsStr::new("false"),
        ],
        values,
        Duration::from_secs(5),
    )?;
    if !palette_output.status.success() {
        return Err(format!(
            "Appearance palette failed: {mode}: {}",
            String::from_utf8_lossy(&palette_output.stderr)
        )
        .into());
    }
    let palette: Value = serde_json::from_slice(&palette_output.stdout)?;
    Ok(palette)
}

pub(super) fn render(
    (mode, scale): (&str, u32),
    Context {
        args,
        output,
        values,
    }: Context<'_>,
    requested: &[Value],
    results: &mut Vec<Value>,
    palette: &Value,
) -> Result<()> {
    let stem = format!("{mode}-{scale}x");
    let config = json!({
        "family": &args.family,
        "background": palette["background"],
        "foreground": palette["text"],
        "muted": palette["muted"],
        "scale": scale,
        "cases": requested,
    });
    let input = output.join(format!("{stem}.json"));
    let picture = output.join(format!("{stem}.png"));
    fs::write(&input, serde_json::to_vec(&config)?)?;
    let rendered = command_output(
        &args.probe,
        &[input.as_os_str(), picture.as_os_str()],
        values,
        Duration::from_secs(30),
    )?;
    let diagnostics = String::from_utf8(rendered.stderr)?;
    fs::write(output.join(format!("{stem}.log")), &diagnostics)?;
    if !rendered.status.success() || diagnostics.to_lowercase().contains("warning") {
        return Err(format!("Typography probe failed: {stem}: {diagnostics}").into());
    }
    let mut shaped: Value = serde_json::from_slice(&rendered.stdout)?;
    validate_metrics(requested, &shaped)?;
    let image = image::open(&picture)?.into_rgb8();
    for (index, case) in requested.iter().enumerate() {
        if !painted_row(&image, index, scale)? {
            return Err(format!("Unpainted corpus row: {}", case["name"]).into());
        }
        if color_emoji_in_row(&image, index, scale) != case["emoji"].as_bool().unwrap_or(false) {
            return Err(format!("Unexpected color emoji pixels: {}", case["name"]).into());
        }
    }
    shaped
        .as_object_mut()
        .ok_or("Probe result is not an object")?
        .insert("mode".to_owned(), json!(mode));
    results.push(shaped);
    Ok(())
}
