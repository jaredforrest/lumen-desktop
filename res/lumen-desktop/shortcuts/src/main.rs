//! Typed shortcut inventory, collision diagnostics and reachable UI hints.
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::PathBuf,
    process::ExitCode,
};

#[derive(Clone)]
struct Physical {
    key: String,
    modifiers: Vec<&'static str>,
    trigger: String,
    device: String,
    locked: bool,
    inhibited: bool,
}
impl Physical {
    fn json(&self) -> Value {
        json!({"key":self.key,"modifiers":self.modifiers,"trigger":self.trigger,
        "device":self.device,"locked":self.locked,"inhibited":self.inhibited})
    }
}
struct Binding {
    raw: Value,
    id: String,
    action: String,
    chord: String,
    scope: String,
    app: String,
    mode: String,
    owner: String,
    enabled: bool,
    physical: Physical,
}

mod binding;
mod chord;
use binding::binding;
use chord::chord;
mod registry;
use registry::validate;
fn run() -> Result<ExitCode, String> {
    let mut args = env::args_os().skip(1);
    let source = PathBuf::from(args.next().ok_or("Registry path required")?);
    let mut output = None;
    if let Some(flag) = args.next() {
        if flag != "--output" {
            return Err("Unknown option".into());
        }
        output = Some(PathBuf::from(args.next().ok_or("Output path required")?));
    }
    if args.next().is_some() {
        return Err("Unknown option".into());
    }
    let source = fs::read(source).map_err(|error| error.to_string())?;
    let value = serde_json::from_slice(&source).map_err(|error| error.to_string())?;
    let result = validate(value)?;
    let encoded = serde_json::to_string_pretty(&result).map_err(|error| error.to_string())? + "\n";
    if let Some(path) = output {
        fs::write(path, encoded).map_err(|error| error.to_string())?;
    } else {
        print!("{encoded}");
    }
    if result["valid"] == false {
        for row in result["diagnostics"]
            .as_array()
            .ok_or("Missing shortcut diagnostics")?
        {
            eprintln!(
                "Shortcut collision: {} ({})",
                row["bindings"]
                    .as_array()
                    .ok_or("Missing shortcut diagnostic bindings")?
                    .iter()
                    .map(|v| v.as_str().unwrap_or(""))
                    .collect::<Vec<_>>()
                    .join(", "),
                row["chord"].as_str().unwrap_or("")
            );
        }
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            println!(
                "{}",
                json!({"valid":false,"diagnostics":[{"code":"invalid_registry","message":error}]})
            );
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{chord, validate};
    use serde_json::json;
    #[test]
    fn canonical_order_covers_every_physical_modifier() {
        let parsed = chord("Super+CapsLock+ALT+Ctrl+Mod5+Shift+Mod3+Mod2+x").unwrap();
        assert_eq!(
            parsed.modifiers,
            ["Shift", "Lock", "Control", "Mod1", "Mod2", "Mod3", "Mod4", "Mod5"]
        );
    }
    #[test]
    fn aliases_collide_and_scope_is_explicit() {
        let result = validate(json!({"version":1,"bindings":[
            {"id":"first","action":"one","chord":"Mod4+Control+Shift+f"},
            {"id":"other","action":"two","chord":"Shift+Ctrl+Super+F"}]}))
        .unwrap();
        assert_eq!(result["valid"], false);
        assert_eq!(
            result["diagnostics"][0]["bindings"],
            json!(["first", "other"])
        );
        assert!(chord("Ctrl+Control+x").is_err());
    }
}
