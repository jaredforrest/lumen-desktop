use super::*;

pub(super) fn capability_record(
    observations: Vec<Value>,
    capability: &str,
    (provider, version): (&str, &str),
    tool: &str,
    digest: &Value,
) -> Value {
    let supported = supported_actions(&observations);
    let unsupported = observations
        .iter()
        .filter(|item| {
            matches!(
                item["result"]["status"].as_str(),
                Some("unsupported" | "provider_defect")
            )
        })
        .map(|item| {
            json!({
                "action": item["result"]["action"],
                "outcome": item["result"]["status"],
                "reason": item["result"].get("reason").cloned().unwrap_or(Value::Null),
            })
        })
        .collect::<Vec<_>>();
    let differences = observations
        .iter()
        .filter(|item| {
            matches!(
                item["result"]["status"].as_str(),
                Some("degraded" | "provider_defect")
            )
        })
        .map(|item| item["result"].clone())
        .collect::<Vec<_>>();
    let status = if supported.is_empty() && unsupported.is_empty() && differences.is_empty() {
        "unassessed"
    } else {
        "implemented_unverified"
    };
    json!({
        "capability_id": capability,
        "provider_app_id": provider,
        "provider_version": version,
        "supported_actions": supported,
        "unsupported_actions": unsupported,
        "backend": {"kind": "installed_provider", "tool": tool, "sha256": digest,
            "scope": "Synthetic CLI and explicitly listed native scenarios only"},
        "permission_set": {"files": "Disposable namespace artifact files only", "network": "Loopback only; no external \
            routes", "devices": "No host display, audio, camera or render devices"},
        "offline_policy": {"tested": "All retained scenarios ran without external networking",
            "unassessed": "Provider network features and accounts"},
        "scenario_results": observations,
        "reference_evidence": [],
        "compatibility_differences": differences,
        "status": status,
        "unverified_actions": [scope(capability)],
        "scope_complete": false,
    })
}

fn supported_actions(observations: &[Value]) -> Vec<Value> {
    observations
        .iter()
        .filter(|item| item["result"]["status"] == "fixture_verified")
        .filter_map(|item| item["result"].get("action").cloned())
        .collect()
}

pub(super) fn pdf_record() -> Value {
    json!({
        "capability_id": "APP-OFFICE-07", "provider_app_id": null, "provider_version": null,
        "supported_actions": [], "unsupported_actions": [], "backend": null,
        "permission_set": {},
        "offline_policy": {"unassessed": "No interactive PDF provider has been selected or assessed"},
        "scenario_results": [], "reference_evidence": [], "compatibility_differences": [],
        "status": "unassessed", "unverified_actions": [scope("APP-OFFICE-07")], "scope_complete": false,
    })
}
