use super::{Observer, Value, json, modifiers, text, xkb};
/// Candidate preflight is conservative: no native entry is excluded as an
/// allegedly old owned command. Typed metadata alone cannot prove that identity.
pub fn preflight(
    seats: &Value,
    registry: &Value,
    id: &str,
    session: &str,
) -> Result<Value, String> {
    let (key, mods) = candidate(registry, id)?;
    if seats
        .as_array()
        .is_none_or(|a| a.is_empty() || a.len() > 16)
    {
        return Err("Native candidate seats unavailable".into());
    }
    let scope = &seats[0]["lumen_shortcut_layout"]["bindings"];
    if scope["bounded"] != true || scope["activeMode"] != "default" {
        return Err("Native candidate analysis unavailable outside the default mode".into());
    }
    let mut augmented = seats.clone();
    let records = augmented[0]["lumen_shortcut_layout"]["bindings"]["records"]
        .as_array_mut()
        .filter(|a| a.len() < 2048)
        .ok_or("Native candidate binding limit exceeded")?;
    records.push(json!({"kind":"symbol","keys":[key],"mode":"default","device":"*","modifiers":mods,"group":null,
                "release":false,"locked":false,"inhibited":false,"noRepeat":false}));
    let result = Observer::default().observe(&augmented, registry, session)?;
    for seat in result["seats"]
        .as_array()
        .ok_or("Candidate seats unavailable")?
    {
        check_seat(seat)?;
    }
    Ok(
        json!({"version":1,"valid":true,"generation":result["generation"],
                "boundary":
                    "Current seat layouts and actual native chords only; opaque command identity is unverified"}),
    )
}

fn candidate(registry: &Value, id: &str) -> Result<(u32, u8), String> {
    let row = registry["bindings"]
        .as_array()
        .ok_or("Candidate bindings unavailable")?
        .iter()
        .find(|r| r["id"] == id && r["enabled"] == true)
        .ok_or("Candidate binding unavailable")?;
    if row["mode"] != "default" {
        return Err("Candidate must use the default mode".into());
    }
    let physical = &row["physical"];
    let key = xkb::symbol(text(physical, "key", 512)?);
    if key == 0 {
        return Err("Candidate symbol unavailable".into());
    }
    let mods = modifiers(
        physical,
        "Candidate modifiers unavailable",
        "Candidate modifier unavailable",
    )?;
    if physical["device"] != "*" || physical["trigger"] != "press" {
        return Err("Candidate must be a wildcard-device press binding".into());
    }
    Ok((key, mods))
}
fn check_seat(seat: &Value) -> Result<(), String> {
    let native = seat["native"]
        .as_array()
        .and_then(|r| r.last())
        .ok_or("Candidate native analysis unavailable")?;
    if native["reachable"] != true {
        return Err("Candidate symbol is unreachable on a current seat keyboard layout".into());
    }
    if native["conflicts"].as_array().is_none_or(|a| !a.is_empty()) {
        return Err("Candidate physically overlaps an actual native binding. Command identity is unverified, so \
            existing bindings were not excluded; previous map retained".into());
    }
    if seat["native"]
        .as_array()
        .is_some_and(|r| r.iter().any(unsupported))
    {
        return Err("Candidate physical analysis is incomplete for multi-key or device-specific native bindings; \
            previous map retained".into());
    }
    Ok(())
}
fn unsupported(r: &Value) -> bool {
    r["identity"]["keys"]
        .as_array()
        .is_some_and(|k| k.len() != 1)
        || r["identity"]["device"] != "*"
}
