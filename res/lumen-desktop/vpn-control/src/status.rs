use super::{Value, command, json, text, which};
fn mullvad_status() -> Value {
    let installed = which("mullvad").is_some();
    let mut status = json!({"installed":installed,"state":"unavailable","account":false,"expires":"","location":"",
            "relay":""});
    if !installed {
        return status;
    }
    match command(&["mullvad", "status", "--json"], None, 8)
        .and_then(|s| serde_json::from_str::<Value>(&s).map_err(|e| e.to_string()))
    {
        Ok(data) => {
            status["state"] = json!(data["state"].as_str().unwrap_or("unknown"));
            let location = &data["details"]["location"];
            status["location"] = json!(
                [text(location, "city"), text(location, "country")]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        Err(error) => status["error"] = json!(error),
    }
    match command(&["mullvad", "account", "get"], None, 8) {
        Ok(output) => {
            account_details(&mut status, &output);
        }
        Err(error) => {
            if !error.contains("Not logged in") {
                status["accountError"] = json!("Account status unavailable");
            }
        }
    }
    if let Ok(output) = command(&["mullvad", "relay", "get"], None, 8) {
        if let Some(value) = output
            .lines()
            .find_map(|line| line.trim_start().strip_prefix("Location:").map(str::trim))
        {
            status["relay"] = json!(value);
        }
    }
    status
}

fn account_details(status: &mut Value, output: &str) {
    for line in output.lines() {
        let line = line.trim_start();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if ["mullvad account", "account number"].contains(&key.trim().to_ascii_lowercase().as_str())
        {
            status["account"] = json!(true);
        }
        if key.trim().eq_ignore_ascii_case("Expires at") {
            let date = value.trim().get(..10).unwrap_or("");
            if valid_expiry(date) {
                status["expires"] = json!(date);
            }
        }
    }
    if status["account"] != true {
        status["expires"] = json!("");
    }
}
pub(super) fn tailscale_status() -> Value {
    let installed = which("tailscale").is_some();
    let mut status = json!({"installed":installed,"state":"unavailable","online":false,"peers":0,
        "tailnet":"","exitNode":"","exitNodes":[],"health":[]});
    if !installed {
        return status;
    }
    match command(&["tailscale", "status", "--json"], None, 8)
        .and_then(|s| serde_json::from_str::<Value>(&s).map_err(|e| e.to_string()))
    {
        Ok(data) => {
            status["state"] = json!(data["BackendState"].as_str().unwrap_or("unknown"));
            status["online"] =
                json!(data["Self"]["Online"] == true && status["state"] == "Running");
            status["tailnet"] = json!(text(&data["CurrentTailnet"], "Name"));
            status["exitNode"] = json!(text(&data["ExitNodeStatus"], "ID"));
            peers(&mut status, &data);
            status["health"] = json!(
                data["Health"]
                    .as_array()
                    .map(|rows| rows
                        .iter()
                        .take(3)
                        .map(|row| row
                            .as_str()
                            .unwrap_or("")
                            .chars()
                            .take(180)
                            .collect::<String>())
                        .collect::<Vec<_>>())
                    .unwrap_or_default()
            );
        }
        Err(error) => status["error"] = json!(error),
    }
    status
}

fn peers(status: &mut Value, data: &Value) {
    let mut nodes = Vec::new();
    let mut peers = 0;
    if let Some(items) = data["Peer"].as_object() {
        for peer in items.values() {
            if peer["Online"] == true {
                peers += 1;
            }
            let id = text(peer, "ID");
            if peer["ExitNodeOption"] == true && !id.is_empty() {
                let name = [text(peer, "DNSName"), text(peer, "HostName"), "Exit node"]
                    .into_iter()
                    .find(|s| !s.is_empty())
                    .unwrap_or("Exit node")
                    .trim_end_matches('.');
                nodes.push(json!({"id":id,"name":name}));
            }
        }
    }
    nodes.sort_by_key(|node| text(node, "name").to_lowercase());
    status["peers"] = json!(peers);
    status["exitNodes"] = json!(nodes);
}
pub(super) fn status() -> Value {
    json!({"mullvad":mullvad_status(),"tailscale":tailscale_status()})
}
fn valid_expiry(date: &str) -> bool {
    date.len() == 10
        && date.bytes().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}
