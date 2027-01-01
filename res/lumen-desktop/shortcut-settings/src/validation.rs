use super::{Duration, Result, Snapshot, Value, Write, candidate, directory, json, process};
pub(super) fn validate(s: &Snapshot, row: &Value, chord: Option<&str>) -> Result<()> {
    let bindings = candidate_bindings(s, row, chord)?;
    let path = directory()?.join(format!("candidate-{}.json", std::process::id()));
    let mut candidate = candidate::Candidate::create(path)?;
    candidate
        .file
        .write_all(
            json!({"version":1,"bindings":bindings})
                .to_string()
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
    let result = process::run(
        "lumen-shortcuts",
        &[candidate.path().to_str().ok_or("Invalid validation path")?],
        Duration::from_secs(5),
        &directory()?.join("validator-diagnostic.log"),
    );
    drop(candidate);
    let result = result?;
    if !result.success {
        let value: Value = serde_json::from_slice(&result.stdout).unwrap_or(Value::Null);
        return Err(format!(
            "Shortcut rejected; previous map retained. {}",
            value["diagnostics"]
                .to_string()
                .chars()
                .take(2000)
                .collect::<String>()
        ));
    }
    if chord.is_some() {
        preflight(row, &result.stdout)?;
    }
    Ok(())
}

fn candidate_bindings(s: &Snapshot, row: &Value, chord: Option<&str>) -> Result<Vec<Value>> {
    let mut bindings = Vec::new();
    for binding in s.registry["bindings"]
        .as_array()
        .ok_or("Invalid shortcut registry")?
    {
        if row["enabled"] == true
            && binding["id"]
                == format!(
                    "sway:{}",
                    row["chord"].as_str().ok_or("Invalid configured chord")?
                )
        {
            continue;
        }
        let mut binding = binding
            .as_object()
            .ok_or("Invalid configured binding")?
            .clone();
        binding.remove("physical");
        bindings.push(Value::Object(binding));
    }
    if let Some(chord) = chord {
        bindings.push(json!({"id":row["id"],"action":row["action"],"chord":chord,"scope":"global","owner":"desktop"}));
    }
    Ok(bindings)
}
fn preflight(row: &Value, stdout: &[u8]) -> Result<()> {
    let candidate: Value =
        serde_json::from_slice(stdout).map_err(|_| "Validated shortcut candidate unavailable")?;
    let candidate_path =
        directory()?.join(format!("physical-candidate-{}.json", std::process::id()));
    let mut owned = candidate::Candidate::create(candidate_path)?;
    owned
        .file
        .write_all(candidate.to_string().as_bytes())
        .map_err(|_| "Could not write physical candidate")?;
    let result = process::run(
        "lumen-shortcut-layout",
        &[
            "preflight",
            owned
                .path()
                .to_str()
                .ok_or("Invalid physical candidate path")?,
            row["id"].as_str().ok_or("Invalid candidate identity")?,
        ],
        Duration::from_secs(5),
        &directory()?.join("physical-validator-diagnostic.log"),
    );
    drop(owned);
    let result = result?;
    let value: Value = serde_json::from_slice(&result.stdout)
        .map_err(|_| "Physical shortcut analysis unavailable; previous map retained")?;
    if !result.success || value["valid"] != true {
        return Err(format!(
            "Physical shortcut rejected; previous map retained. {}",
            value["error"]
                .as_str()
                .unwrap_or("Native layout analysis unavailable")
        ));
    }
    Ok(())
}
