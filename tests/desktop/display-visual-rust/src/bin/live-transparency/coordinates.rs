use super::*;
fn shift_rect(rect: &mut Value, x: f64, y: f64) {
    if rect.is_object() {
        rect["x"] = json!(rect["x"].as_f64().unwrap_or(0.0) + x);
        rect["y"] = json!(rect["y"].as_f64().unwrap_or(0.0) + y);
    }
}
pub(super) fn state(f: &Session, qml: &Path, output_rect: &Value) -> Result<Value> {
    let mut value: Value = serde_json::from_str(&ipc(f, qml, "state", &[])?)?;
    let origin = surface_origin(f, output_rect, &mut value)?;
    shift_rect(&mut value["window"], origin.0, origin.1);
    shift_rect(&mut value["target"], origin.0, origin.1);
    for key in ["actions", "texts"] {
        if let Some(rows) = value[key].as_array_mut() {
            for row in rows {
                shift_rect(&mut row["rect"], origin.0, origin.1);
            }
        }
    }
    let dock_origin = dock_origin(output_rect, &value)?;
    shift_rect(&mut value["dock"]["rect"], dock_origin.0, dock_origin.1);
    fs::write(
        f.out.join("last-state.json"),
        serde_json::to_string_pretty(&value)?,
    )?;
    Ok(value)
}
fn dock_origin(output_rect: &Value, value: &Value) -> Result<(f64, f64)> {
    Ok((
        number(output_rect, "x")?
            + (number(output_rect, "width")? - number(&value["dock"], "width")?) / 2.0,
        number(output_rect, "y")? + number(output_rect, "height")?
            - number(&value["dock"], "height")?
            - number(&value["dock"], "marginBottom")?,
    ))
}

fn surface_origin(f: &Session, output_rect: &Value, value: &mut Value) -> Result<(f64, f64)> {
    let name = value["active"].as_str().unwrap_or("").to_owned();
    let origin = if let Some(t) = title(&name) {
        if let Some(observed) = native(f, t)? {
            (
                number(&observed["rect"], "x")?,
                number(&observed["rect"], "y")?,
            )
        } else {
            value["window"] = Value::Null;
            (0.0, 0.0)
        }
    } else if name == "dock" {
        dock_origin(output_rect, &value)?
    } else {
        (
            number(output_rect, "x")? + number(output_rect, "width")?
                - value["window"]["width"].as_f64().unwrap_or(0.0)
                - value["layerMargins"]["right"].as_f64().unwrap_or(0.0),
            number(output_rect, "y")? + value["layerMargins"]["top"].as_f64().unwrap_or(0.0),
        )
    };
    Ok(origin)
}
