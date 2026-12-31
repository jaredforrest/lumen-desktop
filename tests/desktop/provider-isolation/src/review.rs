use super::*;

fn update(path: &Path, args: &[String], data: &mut Value) -> Result<()> {
    let next: Value = serde_json::from_str(&args[2])?;
    if args[0] == "patch" {
        let patch = next.as_object().ok_or("Review patch must be an object")?;
        let section = data[&args[1]]
            .as_object_mut()
            .ok_or("Review section must be an object")?;
        for (key, value) in patch {
            section.insert(key.clone(), value.clone());
        }
    } else {
        data[&args[1]] = next;
    }
    let pending = path.with_extension("pending");
    fs::write(&pending, serde_json::to_vec(&data)?)?;
    fs::rename(pending, path)?;
    Ok(())
}

pub(super) fn review_settings(path: &Path, args: &[String]) -> Result<String> {
    if fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err("Review settings cannot follow symlinks".into());
    }
    let mut data: Value = serde_json::from_slice(&fs::read(path)?)?;
    match args.first().map(String::as_str) {
        Some("read") if args.len() == 1 => {}
        Some("set" | "patch") if args.len() == 3 && data.get(&args[1]).is_some() => {
            update(path, args, &mut data)?;
        }
        _ => return Err("Unsupported private review settings request".into()),
    }
    Ok(format!("{data}\n"))
}
pub(super) fn review_displays(input: &str) -> Result<String> {
    let request: Value = serde_json::from_str(input)?;
    if request["action"] != "status" {
        return Err("Review display discovery rejects mutations".into());
    }
    Ok(format!(
        "{}\n",
        json!({"outputs":[
        {"name":"DP-1","label":"Studio Display","mode":"2560x1440@60.000Hz",
            "modes":["2560x1440@60.000Hz","1920x1080@60.000Hz"],"scale":1.25,"x":0,"y":0,"enabled":true},
        {"name":"eDP-1","label":"Laptop Display","mode":"1920x1080@60.000Hz","modes":["1920x1080@60.000Hz"],"scale":1,
            "x":2048,"y":360,"enabled":true}
    ],"pending":"","seconds":0})
    ))
}
