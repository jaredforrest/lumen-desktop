use super::{DisplayResult, Value, json, output};
pub(super) fn output_data() -> DisplayResult<Vec<Value>> {
    serde_json::from_slice::<Vec<Value>>(&output("swaymsg", &["-r", "-t", "get_outputs"], 4)?)
        .map_err(|error| error.to_string())
}

pub(super) fn mode_string(mode: &Value) -> DisplayResult<String> {
    let width = mode["width"].as_i64().ok_or("Missing display width")?;
    let height = mode["height"].as_i64().ok_or("Missing display height")?;
    let refresh = mode["refresh"].as_f64().ok_or("Missing display refresh")?;
    Ok(format!("{width}x{height}@{:.3}Hz", refresh / 1000.0))
}

pub(super) fn identity(output: &Value) -> Value {
    json!([
        output["name"],
        output["make"],
        output["model"],
        output["serial"]
    ])
}

pub(super) fn setting(output: &Value) -> DisplayResult<Value> {
    Ok(json!({"name":output["name"],"identity":identity(output),
        "mode":mode_string(&output["current_mode"] )?,"scale":output["scale"],
        "x":output["rect"]["x"],"y":output["rect"]["y"]}))
}

fn position(value: Option<&Value>) -> DisplayResult<i64> {
    let number = match value {
        None => 0,
        Some(Value::Number(n)) => n.as_i64().ok_or("Invalid position")?,
        Some(Value::String(s)) => s.parse().map_err(|_| "Invalid position")?,
        _ => return Err("Invalid position".into()),
    };
    if !(-32768..=32767).contains(&number) {
        return Err("Display position is out of range".into());
    }
    Ok(number)
}

pub(super) fn validate(data: &Value, outputs: &[Value]) -> DisplayResult<Value> {
    let screen = outputs
        .iter()
        .find(|item| item["name"] == data["name"] && item["active"] == true)
        .ok_or("The display is no longer connected")?;
    let mode = data["mode"]
        .as_str()
        .ok_or("Choose a mode reported by this display")?;
    let mut reported = screen["modes"]
        .as_array()
        .ok_or("Display modes are unavailable")?
        .iter()
        .map(mode_string)
        .collect::<DisplayResult<Vec<_>>>()?;
    if !screen["current_mode"].is_null() {
        reported.push(mode_string(&screen["current_mode"])?);
    }
    if !reported.iter().any(|item| item == mode) {
        return Err("Choose a mode reported by this display".into());
    }
    let scale = match data.get("scale") {
        None => 1.0,
        Some(value) => value.as_f64().ok_or("Choose a supported scale")?,
    };
    if ![1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0].contains(&scale) {
        return Err("Choose a supported scale".into());
    }
    Ok(
        json!({"name":screen["name"],"identity":identity(screen),"mode":mode,"scale":scale,
        "x":position(data.get("x"))?,"y":position(data.get("y"))?}),
    )
}

pub(super) fn apply_one(data: &Value) -> DisplayResult<()> {
    let name = serde_json::to_string(&data["name"]).map_err(|error| error.to_string())?;
    let mode = serde_json::to_string(&data["mode"]).map_err(|error| error.to_string())?;
    let command = format!(
        "output {name} mode {mode} scale {} position {} {}",
        data["scale"], data["x"], data["y"]
    );
    let replies: Vec<Value> = serde_json::from_slice(&output("swaymsg", &["-r", &command], 5)?)
        .map_err(|error| error.to_string())?;
    if replies.is_empty() || !replies.iter().all(|reply| reply["success"] == true) {
        return Err("The compositor rejected the display setting".into());
    }
    Ok(())
}
