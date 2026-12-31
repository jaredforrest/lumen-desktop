use super::{
    Duration, MetadataExt, Path, Result, Value, fallback, fs, json, lock, runtime, status,
    sway, symlink, thread,
};
pub(super) fn apply() -> Result<Value> {
    let _lock = lock(&runtime()?.join("wallpaper-render.lock"))?;
    let snapshot = status()?;
    let directory = runtime()?.join("wallpaper-images");
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    for output in snapshot["outputs"]
        .as_array()
        .ok_or("Invalid wallpaper status")?
    {
        apply_output(&directory, output)?;
    }
    Ok(snapshot)
}

fn apply_output(directory: &Path, output: &Value) -> Result<()> {
    let image = if output["fallback"] == true {
        fallback()
    } else {
        output["image"].as_str().ok_or("Missing image")?.to_owned()
    };
    let reference = directory.join(format!(
        "{}.png",
        output["key"].as_str().ok_or("Missing display key")?
    ));
    let pending = reference.with_extension("new");
    if pending.exists() {
        fs::remove_file(&pending).map_err(|e| e.to_string())?;
    }
    symlink(&image, &pending).map_err(|e| e.to_string())?;
    fs::rename(&pending, &reference).map_err(|e| e.to_string())?;
    let command = format!(
        "output {} bg {} fill \"#202024\"",
        output["name"],
        json!(reference.to_string_lossy())
    );
    let reply = sway(&[&command])?;
    if reply
        .as_array()
        .is_none_or(|rows| rows.is_empty() || !rows.iter().all(|row| row["success"] == true))
    {
        return Err(format!(
            "The compositor rejected the background for {}",
            output["name"].as_str().unwrap_or("")
        ));
    }
    Ok(())
}
pub(super) fn watch() -> Result<()> {
    let mut previous = Value::Null;
    loop {
        let result = (|| -> Result<()> {
            let snapshot = status()?;
            let signatures: Vec<Value> = snapshot["outputs"]
                .as_array()
                .ok_or("Invalid wallpaper status")?
                .iter()
                .map(|row| {
                    let path = row["image"].as_str().unwrap_or("");
                    let path = if path.is_empty() {
                        fallback()
                    } else {
                        path.to_owned()
                    };
                    let stamp = fs::metadata(&path).ok().map(|item| {
                        json!([
                            item.mtime_nsec() as i128 + item.mtime() as i128 * 1_000_000_000,
                            item.len(),
                            item.ino()
                        ])
                    });
                    json!([row, stamp])
                })
                .collect();
            let signature = json!(signatures);
            if signature != previous {
                apply()?;
                previous = signature;
            }
            Ok(())
        })();
        if let Err(error) = result {
            println!("{}", json!({"error":error}));
        }
        thread::sleep(Duration::from_secs(2));
    }
}
