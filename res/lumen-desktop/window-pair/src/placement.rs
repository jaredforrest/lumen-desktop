use super::{Value, active_pair, identity};
pub(super) fn candidates(current: &[Value], source_id: u64) -> Vec<Value> {
    let candidates = current
        .iter()
        .filter(|window| {
            let pair = &window["pair"];
            window["id"].as_u64() != Some(source_id)
                && pair["eligible"].as_bool() == Some(true)
                && !active_pair(&pair["id"])
                && !active_pair(&pair["survivor"])
                && !(window["app"] == "org.quickshell"
                    && matches!(
                        window["title"].as_str(),
                        Some("Paired Windows" | "Window Overview" | "Quick Look")
                    ))
        })
        .cloned()
        .collect::<Vec<_>>();
    candidates
}
pub(super) fn command(
    action: &str,
    object: &serde_json::Map<String, Value>,
    current: &[Value],
    source_id: u64,
) -> Result<String, String> {
    let command = match action {
        "create" | "replace" => {
            let candidate_id = identity(object.get("partner"))?;
            let candidate = current.iter().find(|window| {
                window["id"].as_u64() == Some(candidate_id)
                    && window["pid"].as_u64() == object.get("partnerPid").and_then(Value::as_u64)
            });
            if candidate.is_none() || candidate_id == source_id {
                return Err("The selected partner is no longer available".into());
            }
            if action == "replace" {
                format!("lumen_pair replace {source_id} {candidate_id}")
            } else {
                match object.get("side").and_then(Value::as_str) {
                    Some("left") => format!("lumen_pair create {source_id} {candidate_id}"),
                    Some("right") => format!("lumen_pair create {candidate_id} {source_id}"),
                    _ => return Err("Choose the left or right side".into()),
                }
            }
        }
        "swap" | "leave" => format!("lumen_pair {action} {source_id}"),
        "ratio" => {
            let ratio = object
                .get("ratio")
                .and_then(Value::as_f64)
                .filter(|value| value.is_finite() && *value > 0.0 && *value < 1.0)
                .ok_or("Choose a valid division")?;
            format!("lumen_pair ratio {source_id} {ratio}")
        }
        _ => return Err("Unknown paired placement action".into()),
    };
    Ok(command)
}
