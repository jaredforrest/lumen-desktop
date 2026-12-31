use super::{ACTIONS, CORNERS, HashSet, MODIFIERS, Result, Value, json};
pub(super) fn validate(value: &Value) -> Result<Value> {
    let supplied = value.as_object().ok_or("Unknown corner")?;
    if supplied.keys().any(|key| !CORNERS.contains(&key.as_str())) {
        return Err("Unknown corner".into());
    }
    let mut result = json!({});
    for corner in CORNERS {
        let default = json!({});
        let item = supplied.get(*corner).unwrap_or(&default);
        let fields = item.as_object().ok_or("Invalid corner configuration")?;
        if fields.keys().any(|key| {
            !["action", "modifiers", "allowFullscreen", "allowAdjacent"].contains(&key.as_str())
        }) {
            return Err("Invalid corner configuration".into());
        }
        let action = item
            .get("action")
            .map_or(Some("disabled"), Value::as_str)
            .ok_or("Unsupported corner action or modifiers")?;
        let modifiers = item.get("modifiers").cloned().unwrap_or_else(|| json!([]));
        let modifiers = modifiers
            .as_array()
            .ok_or("Unsupported corner action or modifiers")?;
        let mut seen = HashSet::new();
        if !ACTIONS.contains(&action)
            || modifiers.iter().any(|item| {
                item.as_str()
                    .is_none_or(|value| !MODIFIERS.contains(&value) || !seen.insert(value))
            })
        {
            return Err("Unsupported corner action or modifiers".into());
        }
        let fullscreen = item
            .get("allowFullscreen")
            .map_or(Some(false), Value::as_bool)
            .ok_or("Corner safeguards must be boolean")?;
        let adjacent = item
            .get("allowAdjacent")
            .map_or(Some(false), Value::as_bool)
            .ok_or("Corner safeguards must be boolean")?;
        result[*corner] = json!({"action":action,"modifiers":modifiers,"allowFullscreen":fullscreen,
                "allowAdjacent":adjacent});
    }
    Ok(result)
}
pub(super) struct CornerPolicy {
    pub(super) config: Value,
    entered: Option<(String, String)>,
}
impl CornerPolicy {
    pub(super) fn new(config: Value) -> Result<Self> {
        Ok(Self {
            config: validate(&config)?,
            entered: None,
        })
    }
    pub(super) fn transition(&mut self, event: &Value) -> Result<Option<String>> {
        if event["kind"] != "lumen-corner" || event["version"] != 1 {
            return Ok(None);
        }
        if event["corner"].is_null() {
            self.entered = None;
            return Ok(None);
        }
        let corner = event["corner"]
            .as_str()
            .ok_or("Invalid native corner transition")?;
        let output = event["output"]
            .as_str()
            .filter(|value| !value.is_empty())
            .ok_or("Invalid native corner transition")?;
        if !CORNERS.contains(&corner) {
            return Err("Invalid native corner transition".into());
        }
        let identity = (output.to_owned(), corner.to_owned());
        if self.entered.as_ref() == Some(&identity) {
            return Ok(None);
        }
        self.entered = Some(identity);
        self.allowed_action(corner, event)
    }
    fn allowed_action(&self, corner: &str, event: &Value) -> Result<Option<String>> {
        let config = &self.config[corner];
        let empty = json!([]);
        let modifiers = event
            .get("modifiers")
            .unwrap_or(&empty)
            .as_array()
            .ok_or("Invalid native modifiers")?;
        if modifiers.iter().any(|value| {
            value
                .as_str()
                .is_none_or(|value| !MODIFIERS.contains(&value))
        }) {
            return Err("Invalid native modifiers".into());
        }
        let (Some(locked), Some(fullscreen), Some(adjacent)) = (
            event["locked"].as_bool(),
            event["fullscreen"].as_bool(),
            event["adjacent"].as_bool(),
        ) else {
            return Ok(None);
        };
        if locked
            || fullscreen && config["allowFullscreen"] != true
            || adjacent && config["allowAdjacent"] != true
        {
            return Ok(None);
        }
        if !config["modifiers"]
            .as_array()
            .is_some_and(|required| required.iter().all(|item| modifiers.contains(item)))
        {
            return Ok(None);
        }
        let action = config["action"].as_str().unwrap_or("disabled");
        Ok(if action == "disabled" {
            None
        } else {
            Some(action.to_owned())
        })
    }
}
