use super::{Args, Command, Value, Write, env, fs, json, valid_option};
fn settings(args: &[&str]) -> Result<Value, String> {
    let output = Command::new("lumen-nix-settings")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let message = serde_json::from_slice::<Value>(&output.stdout)
            .ok()
            .and_then(|value| value["error"].as_str().map(str::to_owned))
            .unwrap_or_else(|| String::from_utf8_lossy(&output.stdout).trim().to_string());
        return Err(message);
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

fn system_info() -> Value {
    let mut name = "NixOS".to_string();
    if let Ok(contents) = fs::read_to_string("/etc/os-release") {
        if let Some(value) = contents
            .lines()
            .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        {
            name = value.trim_matches('"').to_string();
        }
    }
    json!({"system":name,"desktop":if env::var_os("SWAYSOCK").is_some() { "Sway" } else { "Wayland" }})
}

fn update(
    section: &str,
    field: &Option<(String, String)>,
    current: &mut Value,
    error: &str,
) -> Result<(), String> {
    let Some((key, raw)) = field else {
        return Ok(());
    };
    let value: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    if !valid_option(section, key, &value) {
        return Err(error.into());
    }
    let mut patch = serde_json::Map::new();
    patch.insert(key.clone(), value);
    let encoded = Value::Object(patch).to_string();
    *current = settings(&["patch", section, &encoded])?[section].clone();
    Ok(())
}

pub(super) fn output(appearance: &Value, warning: Option<String>) -> Value {
    let mut result = json!({
     "preferences":appearance["preferences"],
     "searchPreferences":appearance["searchPreferences"],
     "notificationsPreferences":appearance["notificationsPreferences"],
     "controlCentrePreferences":appearance["controlCentrePreferences"],
     "menuBarPreferences":appearance["menuBarPreferences"],
     "windowsPreferences":appearance["windowsPreferences"],
     "desktopPreferences":appearance["desktopPreferences"],
     "appearance":appearance,
     "system":system_info()
    });
    if let Some(warning) = warning {
        result["warning"] = json!(warning);
    }
    result
}

pub(super) struct Preferences {
    pub(super) prefs: Value,
    pub(super) search: Value,
    pub(super) notifications: Value,
    pub(super) control: Value,
    pub(super) menu: Value,
    pub(super) windows: Value,
    pub(super) desktop: Value,
}
pub(super) fn load(args: &Args) -> Result<Preferences, String> {
    let all = settings(&["read"])?;
    let prefs = all["appearance"].clone();
    let search = all
        .get("search")
        .cloned()
        .unwrap_or(json!({"disabledProviders":[]}));
    let notifications = all
        .get("notifications")
        .cloned()
        .unwrap_or(json!({"preview":"always","policies":{}}));
    let control = all.get("controlCentre").cloned().unwrap_or(
        json!({"order":["wifi","bluetooth","sharing","media","displays","appearance","focus","brightness","sound"],
                "hidden":[]}));
    let menu = all.get("menuBar").cloned().unwrap_or(json!({"order":["battery","sound","focus","search","controls"],
                "hourCycle":"locale","locale":"","visibility":"desktop","showDate":true,"showWeekday":true,
                "showSeconds":false}));
    let mut windows = all.get("windows").cloned().unwrap_or(json!({"tileMargins":true,"tileGap":8,
                "titlebarDoubleClick":"fill","edgeTiling":true,"optionTiling":true,"topEdgeFill":true,
                "topEdgeOverview":true}));
    if windows.get("groupWindowMode").is_none() {
        windows["groupWindowMode"] = json!("all_together");
    }
    let desktop = all
        .get("desktop")
        .cloned()
        .unwrap_or(json!({"showFiles":false,"fileSort":"name","fileDescending":false}));

    let mut current = Preferences {
        prefs,
        search,
        notifications,
        control,
        menu,
        windows,
        desktop,
    };
    current.edit(args)?;
    Ok(current)
}
impl Preferences {
    fn edit(&mut self, args: &Args) -> Result<(), String> {
        update(
            "menuBar",
            &args.set_menu_bar,
            &mut self.menu,
            "Unsupported menu bar preference or value",
        )?;
        update(
            "desktop",
            &args.set_desktop,
            &mut self.desktop,
            "Unsupported desktop preference or value",
        )?;
        update(
            "windows",
            &args.set_windows,
            &mut self.windows,
            "Unsupported window preference or value",
        )?;
        update(
            "controlCentre",
            &args.set_control_centre,
            &mut self.control,
            "Unsupported control layout preference or value",
        )?;
        update(
            "notifications",
            &args.set_notifications,
            &mut self.notifications,
            "Unsupported notification preference or value",
        )?;
        update(
            "search",
            &args.set_search,
            &mut self.search,
            "Unsupported search preference or value",
        )?;
        clear_search(args)?;
        update(
            "appearance",
            &args.set,
            &mut self.prefs,
            "Unsupported preference or value",
        )?;
        Ok(())
    }
}
fn clear_search(args: &Args) -> Result<(), String> {
    if args.set_search.as_ref().is_some_and(|(key, raw)| {
        key == "queryHistory" && serde_json::from_str::<Value>(raw).ok() == Some(Value::Bool(false))
    }) {
        use std::process::Stdio;
        let mut child = Command::new("timeout")
            .args(["10s", "lumen-search-history"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        child
            .stdin
            .take()
            .ok_or("Search history stdin unavailable")?
            .write_all(b"{\"action\":\"clear\"}\n")
            .map_err(|e| e.to_string())?;
        if !child.wait().map_err(|e| e.to_string())?.success() {
            return Err("Could not clear search history".into());
        }
    }
    Ok(())
}
