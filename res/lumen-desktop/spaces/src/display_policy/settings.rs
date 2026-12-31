use super::{
    HashSet, PathBuf, Result, Value, display_identity, env, fs, identity_record, json, preferences,
};
fn settings_path() -> Vec<PathBuf> {
    if let Some(active) = env::var_os("LUMEN_NIX_SETTINGS_ACTIVE") {
        return vec![PathBuf::from(active)];
    }
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })));
    vec![
        PathBuf::from("/etc/nix/desktop-settings.json"),
        runtime.join("lumen-nix-settings/current/settings.json"),
    ]
}

pub fn configured() -> Result<Value> {
    for path in settings_path() {
        if !path.exists() {
            continue;
        }
        let bytes = fs::read(&path).map_err(|error| error.to_string())?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err("Display preferences exceed the settings read budget".into());
        }
        let value: Value = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        if !value.is_object() {
            return Err("Invalid settings object".into());
        }
        return preferences(value.get("spaces").unwrap_or(&json!({})));
    }
    preferences(&json!({}))
}

pub fn remembered_primary() -> Result<Option<String>> {
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    let path = state.join("lumen-desktop/spaces.json");
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("Display state exceeds the observation budget".into());
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if !value.is_object() {
        return Err("Invalid saved display state".into());
    }
    let Some(key) = value["automatic_primary"].as_str() else {
        return Ok(None);
    };
    identity_record(key)?;
    Ok(Some(key.to_owned()))
}

pub fn primary<'a>(
    preferred: Option<&str>,
    remembered: Option<&str>,
    outputs: &'a [Value],
) -> Result<Option<&'a Value>> {
    let mut active = Vec::new();
    let mut keys = HashSet::new();
    for output in outputs.iter().filter(|output| output["active"] != false) {
        let key = display_identity(output)?;
        if !keys.insert(key) {
            return Err("Ambiguous display identity".into());
        }
        active.push(output);
    }
    let wanted = preferred.or(remembered);
    if let Some(wanted) = wanted {
        identity_record(wanted)?;
        if let Some(row) = active
            .iter()
            .find(|row| display_identity(row).ok().as_deref() == Some(wanted))
        {
            return Ok(Some(row));
        }
        if let Some(name) = wanted.strip_prefix("connector:") {
            if let Some(row) = active.iter().find(|row| row["name"] == name) {
                return Ok(Some(row));
            }
        }
    }
    active.sort_by_key(|row| {
        (
            row["rect"]["x"].as_i64().unwrap_or(0),
            row["rect"]["y"].as_i64().unwrap_or(0),
            display_identity(row).unwrap_or_default(),
        )
    });
    Ok(active.first().copied())
}

pub fn project(
    native: &Value,
    outputs: &[Value],
    desired: &Value,
    remembered: Option<&str>,
) -> Result<Value> {
    let separate = desired["separateDisplays"] == true;
    let preferred = desired["primaryDisplay"].as_str();
    let mut rows = Vec::new();
    for output in outputs.iter().filter(|output| output["active"] == true) {
        let key = display_identity(output)?;
        rows.push(
            json!({"name":output["name"],"identity":identity_record(&key)?,
            "label":output["model"].as_str().filter(|word| !word.is_empty()).unwrap_or(
                output["name"].as_str().unwrap_or(""))}),
        );
    }
    let record = preferred
        .map(identity_record)
        .transpose()?
        .unwrap_or(Value::Null);
    if native.is_null() {
        return Ok(
            json!({"protocolVersion":1,"nativeSupported":false,"session":null,"generation":null,
            "available":false,"applied":false,"independent":true,"separateDisplays":separate,
            "primary":"","primaryDisplay":record,"outputs":rows,
            "error":"Display policy requires the updated compositor; using independent Dock routing"}),
        );
    }
    let generation = generation(native)?;
    let available =
        native["available"] == true && rows.iter().any(|row| row["name"] == native["primary"]);
    let chosen = primary(preferred, remembered, outputs)?;
    let applied = available
        && native["separateDisplays"] == desired["separateDisplays"]
        && chosen.is_some_and(|row| row["name"] == native["primary"]);
    Ok(
        json!({"protocolVersion":1,"nativeSupported":true,"session":native["session"],"generation":generation,
        "available":available,"applied":applied,"independent":separate && native["separateDisplays"] == true,
        "separateDisplays":separate,"primary":if available { native["primary"].as_str().unwrap_or("") } else { "" },
        "primaryDisplay":record,"outputs":rows,
        "error":if applied { "" } else { "Display policy is waiting for a current native registration" }}),
    )
}
fn generation(native: &Value) -> Result<&str> {
    let generation = native["generation"]
        .as_str()
        .ok_or("Updated display policy is unavailable")?;
    if native["version"] != 1
        || native["session"].as_str().is_none_or(|s| {
            s.len() != 32
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        })
        || !native["available"].is_boolean()
        || !native["separateDisplays"].is_boolean()
        || generation.parse::<u64>().is_err()
        || generation != generation.parse::<u64>().unwrap().to_string()
    {
        return Err("Updated display policy is unavailable".into());
    }
    Ok(generation)
}
