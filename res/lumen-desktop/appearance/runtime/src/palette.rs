use super::{ACCENTS, Value, json};
fn luminance(color: &str) -> f64 {
    let channel =
        |index| u8::from_str_radix(&color[index..index + 2], 16).unwrap_or(0) as f64 / 255.0;
    [1, 3, 5]
        .iter()
        .zip([0.2126, 0.7152, 0.0722])
        .map(|(&index, weight)| {
            let value = channel(index);
            (if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }) * weight
        })
        .sum()
}

pub(super) fn contrast(first: &str, second: &str) -> f64 {
    let (a, b) = (luminance(first), luminance(second));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub(super) fn resolve_palette(
    palettes: &Value,
    mode: &str,
    prefs: &Value,
) -> Result<Value, String> {
    let dark_mode = matches!(mode, "dark" | "black");
    let mut colors = palettes[mode].clone();
    let accent = prefs["accent"].as_str().ok_or("Invalid accent")?;
    let (_, light, dark) = ACCENTS
        .iter()
        .find(|(name, _, _)| *name == accent)
        .ok_or("Invalid accent")?;
    colors["accent"] = json!(if dark_mode { dark } else { light });
    colors["error"] = json!(if dark_mode { "#ffaba5" } else { "#b42318" });
    colors["success"] = json!(if dark_mode { "#55d788" } else { "#196633" });
    colors["warning"] = json!(if dark_mode { "#e0b85a" } else { "#775000" });
    colors["destructiveFill"] = json!("#b42318");
    colors["destructiveText"] = json!("#ffffff");
    if dark_mode && ["orange", "yellow", "green", "graphite"].contains(&accent) {
        colors["selectedText"] = json!("#161618");
    }
    if prefs["increaseContrast"] == true {
        colors["text"] = json!(if dark_mode { "#ffffff" } else { "#000000" });
        colors["muted"] = json!(if dark_mode { "#e0e0e0" } else { "#393939" });
        colors["border"] = json!(if dark_mode { "#a8a8ac" } else { "#626266" });
    }
    let selected = colors["selectedText"]
        .as_str()
        .ok_or("Invalid selected text")?;
    let fill = colors["accent"].as_str().ok_or("Invalid accent colour")?;
    if contrast(selected, fill) < 4.5 {
        colors["selectedText"] = json!(if contrast("#ffffff", fill) >= contrast("#000000", fill) {
            "#ffffff"
        } else {
            "#000000"
        });
    }
    Ok(colors)
}
