use super::{
    Duration, Instant, Result, Snapshot, Value, directory, json, process, snapshot, status,
    thread, validation,
};
fn confirms(id: &str, chord: Option<&str>) -> Option<Snapshot> {
    let s = snapshot().ok()?;
    let confirmed = s.catalog["editable"] == true
        && s.runtime.is_some()
        && s.catalog["bindings"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|r| r["id"] == id && r["editable"] == true && effective(&s, r, chord))
        });
    confirmed.then_some(s)
}

fn effective(s: &Snapshot, r: &Value, chord: Option<&str>) -> bool {
    match chord {
        None => {
            r["enabled"] == false
                && r["chord"].is_null()
                && !s.registry["bindings"].as_array().unwrap().iter().any(|b| {
                    b["id"] == format!("sway:{}", r["defaultChord"].as_str().unwrap_or(""))
                        && b["action"] == r["action"]
                        && b["enabled"] == true
                })
        }
        Some(chord) => {
            r["enabled"] == true
                && r["chord"] == chord
                && s.registry["bindings"].as_array().is_some_and(|bindings| {
                    bindings.iter().any(|b| {
                        b["id"] == format!("sway:{chord}")
                            && b["action"] == r["action"]
                            && b["enabled"] == true
                    })
                })
        }
    }
}
pub(super) fn edit(request: &Value, s: &Snapshot) -> Result<Value> {
    let (id, row) = editable(request, s)?;
    let (action, chord) = requested_chord(request, row)?;
    validation::validate(s, row, chord)?;
    let saved = settings(&["read"])?;
    let previous = saved["shortcuts"].clone();
    let mut next = previous.clone();
    let rebindings = next["rebindings"]
        .as_object_mut()
        .ok_or("Authoritative shortcut settings are unavailable")?;
    if action == "restore" {
        rebindings.remove(id);
    } else {
        rebindings.insert(
            id.to_owned(),
            chord.map(|v| json!(v)).unwrap_or(Value::Null),
        );
    }
    if snapshot()?.generation != s.generation {
        return Err("Shortcut configuration changed before saving; retry".into());
    }
    settings(&[
        "compare-set",
        "shortcuts",
        &previous.to_string(),
        &next.to_string(),
    ])?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Some(witness) = confirms(id, chord) {
            let mut reply = status(&witness);
            reply["message"] = json!("Shortcut applied and confirmed in the running compositor");
            return Ok(reply);
        }
        thread::sleep(Duration::from_millis(50));
    }
    rollback(s, next, previous)
}
fn editable<'a>(request: &'a Value, s: &'a Snapshot) -> Result<(&'a str, &'a Value)> {
    if s.catalog["editable"] != true {
        return Err("Shortcut editing requires an explicitly wired consumer configuration".into());
    }
    if s.runtime.is_none() {
        return Err(format!(
            "Shortcut activation is unconfirmed: {}",
            s.runtime_error
        ));
    }
    if request["generation"] != s.generation {
        return Err("Shortcut configuration changed; review it before retrying".into());
    }
    let id = request["id"]
        .as_str()
        .ok_or("A stable binding identity is required")?;
    let row = s.catalog["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id && r["editable"] == true)
        .ok_or("This shortcut is protected or consumer-owned")?;
    Ok((id, row))
}
fn requested_chord<'a>(request: &'a Value, row: &'a Value) -> Result<(&'a str, Option<&'a str>)> {
    let action = request["action"]
        .as_str()
        .ok_or("Edit action is required")?;
    let chord = match action {
        "disable" => None,
        "restore" => Some(
            row["defaultChord"]
                .as_str()
                .ok_or("Default chord is unavailable")?,
        ),
        "set" => Some(
            request["chord"]
                .as_str()
                .ok_or("A symbol chord is required")?,
        ),
        _ => return Err("Unsupported shortcut action".into()),
    };
    if chord.is_some_and(|chord| {
        chord.starts_with("--")
            || chord.is_empty()
            || chord.len() > 512
            || chord.chars().any(char::is_control)
    }) {
        return Err("Use an explicit default-mode press symbol chord".into());
    }
    Ok((action, chord))
}
fn rollback(s: &Snapshot, next: Value, previous: Value) -> Result<Value> {
    if settings(&["read"])?["shortcuts"] != next || snapshot()?.generation != s.generation {
        return Err("Shortcut settings or the effective map changed concurrently; rollback stopped to preserve the \
            newer configuration. Inspect it before retrying.".into());
    }
    let rollback = settings(&[
        "compare-set",
        "shortcuts",
        &next.to_string(),
        &previous.to_string(),
    ]);
    if rollback.is_err() {
        return Err("The effective map did not confirm this edit, and settings rollback failed. Inspect configuration \
            before retrying.".into());
    }
    if settings(&["read"])?["shortcuts"] != previous || snapshot()?.generation != s.generation {
        return Err(
            "Rollback could not confirm the previous settings and effective map. Inspect configuration before retrying."
                .into());
    }
    Err("The consumer did not publish the requested effective shortcut. Previous settings restored; the effective map \
        remains unconfirmed. No successful apply is claimed.".into())
}

fn settings(args: &[&str]) -> Result<Value> {
    let budget = if args.first() == Some(&"read") {
        20
    } else {
        4000
    };
    let result = process::run(
        "lumen-nix-settings",
        args,
        Duration::from_secs(budget),
        &directory()?.join("provider-diagnostic.log"),
    )?;
    let parsed = serde_json::from_slice::<Value>(&result.stdout)
        .map_err(|_| "Settings provider returned an invalid response; outcome is unconfirmed")?;
    if !result.success || parsed.get("error").is_some() {
        return Err(parsed["error"]
            .as_str()
            .unwrap_or("Settings update failed")
            .chars()
            .take(2000)
            .collect());
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests;
