use super::{
    Map, PathBuf, Result, Value, env, fs, identity, image_info, json, key_for, outputs,
    saved,
};
pub(super) fn fallback() -> String {
    env::var("LUMEN_WALLPAPER_FALLBACK").unwrap_or_else(|_| "wallpaper.png".into())
}
fn selected(settings: &Value, output: &Value) -> Value {
    let identity = identity(output);
    let display = &settings["displays"][key_for(&identity)];
    if display["identity"] == identity {
        display["image"].clone()
    } else {
        settings["defaultImage"].clone()
    }
}
pub(super) fn status() -> Result<Value> {
    let settings = saved()?;
    let outputs = outputs()?;
    let connected: Vec<String> = outputs.iter().map(identity).collect();
    let mut rows = Vec::new();
    for output in outputs {
        let identity = identity(&output);
        let image = selected(&settings, &output);
        let (metadata, error) = match image.as_str() {
            Some(path) => match image_info(path) {
                Ok(metadata) => (metadata, "".to_owned()),
                Err(error) => (Value::Null, error),
            },
            None => (Value::Null, String::new()),
        };
        rows.push(
            json!({"identity":identity,"key":key_for(&identity),"name":output["name"],
            "scale":output.get("scale").unwrap_or(&json!(1)),"image":image,
            "metadata":metadata,"fallback":metadata.is_null(),"error":error}),
        );
    }
    let (default_metadata, default_error) = match settings["defaultImage"].as_str() {
        Some(path) => match image_info(path) {
            Ok(metadata) => (metadata, "".to_owned()),
            Err(error) => (Value::Null, error),
        },
        None => (Value::Null, String::new()),
    };
    let disconnected: Vec<Value> = settings["displays"]
        .as_object()
        .into_iter()
        .flat_map(|map| map.iter())
        .filter(|(_, value)| {
            !connected
                .iter()
                .any(|identity| value["identity"] == *identity)
        })
        .map(|(key, value)| {
            let mut row = object(value);
            row.insert("key".into(), json!(key));
            Value::Object(row)
        })
        .collect();
    Ok(
        json!({"available":true,"outputs":rows,"settings":settings,"defaultMetadata":default_metadata,
        "defaultError":default_error,"disconnected":disconnected,"defaultImage":settings["defaultImage"],"error":"",
        "capabilities":{"perDisplay":true,"perDesktop":false,"formats":["PNG","JPEG"],"maxPixels":64000000}}),
    )
}
pub(super) fn object(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}
pub(super) fn browse(path: Option<&str>) -> Result<Value> {
    let home = env::var("HOME").map_err(|e| e.to_string())?;
    let mut folder = PathBuf::from(path.unwrap_or(&home));
    if !folder.is_absolute() {
        return Err("Choose an absolute local folder.".into());
    }
    let mut selected = Value::Null;
    if folder.is_file() {
        selected = json!(folder.to_string_lossy().as_ref());
        folder = folder.parent().ok_or("Invalid image folder")?.to_path_buf();
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(&folder).map_err(|e| e.to_string())? {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        let directory = path.is_dir();
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if directory || matches!(extension.as_str(), "png" | "jpg" | "jpeg") {
            entries.push(
                json!({"name":entry.file_name().to_string_lossy(),"path":path.to_string_lossy(),
                        "directory":directory}),
            );
        }
    }
    entries.sort_by_key(|row| {
        (
            row["directory"] != true,
            row["name"].as_str().unwrap_or("").to_lowercase(),
        )
    });
    let truncated = entries.len() > 1000;
    entries.truncate(1000);
    Ok(json!({"action":"browse","folder":folder.to_string_lossy(),
                "parent":folder.parent().unwrap_or(&folder).to_string_lossy(),
        "selected":selected,"entries":entries,"truncated":truncated,"error":""}))
}
