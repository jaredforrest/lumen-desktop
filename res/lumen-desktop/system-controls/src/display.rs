use super::{
    OpenOptions, OpenOptionsExt, Path, PathBuf, PermissionsExt, Result, Value, env, fs,
    json, run,
};
fn boottime() -> f64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: time is a writable timespec for CLOCK_BOOTTIME and remains initialized on error.
    unsafe {
        libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time);
    }
    time.tv_sec as f64 + time.tv_nsec as f64 / 1e9
}
fn cache_path() -> PathBuf {
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    // SAFETY: getuid returns the per-user cache owner by value and takes no arguments.
    runtime.join(format!("lumen-ddc-{}.json", unsafe { libc::getuid() }))
}
fn locked<T>(file: &Path, action: impl FnOnce() -> Result<T>) -> Result<T> {
    let lock = file.with_extension("lock");
    let handle = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(&lock)
        .map_err(|e| e.to_string())?;
    fs::set_permissions(lock, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    if handle.lock().is_err() {
        return Err("Display cache is unavailable".into());
    }
    action()
}
fn valid_cache(value: &Value) -> bool {
    value.as_object().is_some()
        && value["devices"].as_array().is_some_and(|devices| {
            devices.iter().all(|device| {
                device["bus"]
                    .as_str()
                    .is_some_and(|bus| !bus.is_empty() && bus.bytes().all(|b| b.is_ascii_digit()))
            })
        })
        && ["detected", "read"]
            .iter()
            .all(|key| value[*key].as_f64().is_some())
}
fn topology_identity() -> String {
    if env::var_os("SWAYSOCK").is_none() {
        return String::new();
    }
    run(&["swaymsg", "-r", "-t", "get_outputs"], 12)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|value| {
            value.as_array().map(|outputs| {
                outputs
                    .iter()
                    .map(|output| {
                        json!([
                            output["name"],
                            output["make"],
                            output["model"],
                            output["serial"],
                            output["active"]
                        ])
                    })
                    .collect::<Vec<_>>()
            })
        })
        .and_then(|identity| serde_json::to_string(&identity).ok())
        .unwrap_or_default()
}

mod devices;
use devices::{backlight_device, backlight_displays, backlight_name, detect_devices, vcp_level};
fn read_displays(state: &mut Value, now: f64) {
    let mut values = Vec::new();
    let devices = state["devices"].as_array().cloned().unwrap_or_default();
    for device in &devices {
        let bus = device["bus"].as_str().unwrap_or("");
        if let Ok(output) = run(&["ddcutil", "--bus", bus, "getvcp", "10", "--brief"], 12) {
            if let Some((level, maximum)) = vcp_level(&output) {
                let mut item = device.clone();
                item["level"] = json!(level);
                item["maximum"] = json!(maximum);
                values.push(item);
            }
        } else {
            state["detected"] = json!(0);
        }
    }
    state["displays"] = json!(values);
    state["read"] = json!(now);
}
pub(super) fn displays() -> Result<Value> {
    let file = cache_path();
    locked(&file, || {
        let mut state = fs::read(&file)
            .ok()
            .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
            .filter(valid_cache)
            .unwrap_or_else(|| json!({}));
        let identity = topology_identity();
        let now = boottime();
        if state["identity"] != identity || now - state["detected"].as_f64().unwrap_or(0.) > 300. {
            let detected = run(&["ddcutil", "detect", "--brief"], 12).unwrap_or_default();
            state = json!({"identity":identity,"detected":now,"devices":detect_devices(&detected),"read":0});
        }
        if now - state["read"].as_f64().unwrap_or(0.) > 2. {
            read_displays(&mut state, now);
            fs::write(&file, state.to_string()).map_err(|e| e.to_string())?;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o600))
                .map_err(|e| e.to_string())?;
        }
        let mut values = backlight_displays();
        values.extend(state["displays"].as_array().cloned().unwrap_or_default());
        Ok(json!({"displays":values}))
    })
}
pub(super) fn brightness(bus: &str, value: &str) -> Result<Value> {
    if let Some(name) = backlight_name(bus) {
        let device = backlight_device(Path::new("/sys/class/backlight"), name)
            .ok_or("Backlight is unavailable")?;
        let level = value
            .parse::<u32>()
            .map_err(|_| "Invalid brightness request")?;
        if level as u64 > device["maximum"].as_u64().unwrap_or(0) {
            return Err("Brightness exceeds the device maximum".into());
        }
        // Keep the built-in panel visible even at the slider's minimum.
        run(
            &[
                "brightnessctl",
                "--class=backlight",
                "--device",
                name,
                "set",
                &level.max(1).to_string(),
            ],
            4,
        )?;
        return Ok(json!({"ok":true}));
    }
    if bus.is_empty() || !bus.bytes().all(|b| b.is_ascii_digit()) || value.parse::<u16>().is_err() {
        return Err("Invalid brightness request".into());
    }
    run(&["ddcutil", "--bus", bus, "setvcp", "10", value], 12)?;
    let file = cache_path();
    let _ = locked(&file, || {
        if let Ok(mut state) = fs::read(&file)
            .ok()
            .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
            .ok_or(())
        {
            if state.is_object() {
                state["read"] = json!(0);
                fs::write(&file, state.to_string()).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    });
    Ok(json!({"ok":true}))
}
