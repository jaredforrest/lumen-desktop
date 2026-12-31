use super::*;

pub(super) fn pointer_witness(folder: &std::path::Path) -> Result<Value> {
    let path = folder.join("pointer-0.json");
    if !path.exists() {
        return Ok(Value::Null);
    }
    let bytes = fs::read(path)?;
    require(bytes.len() <= 4096, "Owned pointer witness bound")?;
    // A concurrently replaced diagnostic file can be sampled during its write.
    Ok(serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}
pub(super) fn pointer_matches(
    witness: &Value,
    previous: u64,
    x: i64,
    y: i64,
    node: &Value,
) -> bool {
    let expected_x = x as f64
        - node["rect"]["x"].as_f64().unwrap_or(f64::NAN)
        - node["window_rect"]["x"].as_f64().unwrap_or(f64::NAN);
    let expected_y = y as f64
        - node["rect"]["y"].as_f64().unwrap_or(f64::NAN)
        - node["window_rect"]["y"].as_f64().unwrap_or(f64::NAN);
    witness["index"] == 0
        && matches!(witness["kind"].as_str(), Some("enter" | "motion"))
        && witness["time"].as_u64().is_some()
        && witness["sequence"].as_u64().is_some_and(|s| s > previous)
        && witness["position"][0]
            .as_f64()
            .is_some_and(|p| (p - expected_x).abs() <= 1.0)
        && witness["position"][1]
            .as_f64()
            .is_some_and(|p| (p - expected_y).abs() <= 1.0)
        && witness["width"] == node["window_rect"]["width"]
        && witness["height"] == node["window_rect"]["height"]
}
pub(super) fn require_press_at(
    folder: &std::path::Path,
    x: i64,
    y: i64,
    node: &Value,
) -> Result<()> {
    let bytes = fs::read(folder.join("clicks.jsonl"))?;
    require(bytes.len() <= 65536, "Pointer press journal bound")?;
    let rows = std::str::from_utf8(&bytes)?
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let press = rows
        .iter()
        .rev()
        .find(|row| row["type"] == "ButtonPress")
        .ok_or("Missing actual press")?;
    let expected_x = x as f64
        - node["rect"]["x"].as_f64().ok_or("Press frame x")?
        - node["window_rect"]["x"].as_f64().ok_or("Press client x")?;
    let expected_y = y as f64
        - node["rect"]["y"].as_f64().ok_or("Press frame y")?
        - node["window_rect"]["y"].as_f64().ok_or("Press client y")?;
    require(
        press["index"] == 0
            && press["position"][0]
                .as_f64()
                .is_some_and(|p| (p - expected_x).abs() <= 1.0)
            && press["position"][1]
                .as_f64()
                .is_some_and(|p| (p - expected_y).abs() <= 1.0),
        "Physical press missed exact owned client coordinate",
    )
}
pub(super) fn wait_pointer_witness(
    f: &Fixture,
    folder: &std::path::Path,
    previous: u64,
    x: i64,
    y: i64,
    id: u64,
    label: &str,
) -> Result<()> {
    wait_true(
        "fresh actual owned pointer recipient before physical press",
        || {
            let witness = pointer_witness(folder)?;
            let node = view(f, id)?;
            save(
                &f.options
                    .output
                    .join(format!("{label}-pointer-readiness.json")),
                &json!({"previousSequence":previous,"point":[x,y],"witness":witness,"node":node,"tree":f.tree()?}),
            )?;
            Ok(pointer_matches(&witness, previous, x, y, &node))
        },
    )
}

#[cfg(test)]
mod pointer_witness_tests {
    use super::*;
    #[test]
    fn readiness_requires_fresh_exact_recipient_point_and_client_geometry() {
        let node =
            json!({"rect":{"x":800,"y":432},"window_rect":{"x":2,"y":0,"width":396,"height":216}});
        let witness = json!({"index":0,"sequence":3,"kind":"motion","time":42,"position":[98,100],"width":396,
                "height":216});
        assert!(pointer_matches(&witness, 2, 900, 532, &node));
        assert!(!pointer_matches(&witness, 3, 900, 532, &node));
        assert!(!pointer_matches(&witness, 2, 950, 532, &node));
        assert!(!pointer_matches(&witness, 2, 900, 560, &node));
        for (key, value) in [
            ("index", json!(1)),
            ("kind", json!("press")),
            ("width", json!(300)),
            ("height", json!(200)),
        ] {
            let mut invalid = witness.clone();
            invalid[key] = value;
            assert!(
                !pointer_matches(&invalid, 2, 900, 532, &node),
                "Invalid {key} accepted"
            );
        }
    }
}
