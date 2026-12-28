//! Bounded JSON bridge to explicitly installed VPN clients.
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;

mod client;
mod status;
use client::{command, which};
use status::{status, tailscale_status};
fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}
fn tailscale_action(args: &[&str]) -> Result<()> {
    let mut command_args = vec!["tailscale"];
    command_args.extend_from_slice(args);
    match command(&command_args, None, 25) {
        Ok(_) => Ok(()),
        Err(error) => {
            let lower = error.to_ascii_lowercase();
            if ![
                "access denied",
                "permission denied",
                "not authorized",
                "requires root",
            ]
            .iter()
            .any(|phrase| lower.contains(phrase))
            {
                return Err(error);
            }
            let binary = which("tailscale").ok_or(error.clone())?;
            if which("pkexec").is_none() {
                return Err(error);
            }
            let path = binary.to_str().ok_or("Invalid Tailscale path")?;
            let mut elevated = vec!["pkexec", path];
            elevated.extend_from_slice(args);
            command(&elevated, None, 90).map(|_| ())
        }
    }
}
// Only open the first-party HTTPS authentication endpoint, never arbitrary daemon text.
fn valid_auth_url(url: &str) -> bool {
    url.strip_prefix("https://login.tailscale.com/a/")
        .is_some_and(|token| {
            !token.is_empty()
                && token.len() <= 256
                && token
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        })
}
fn tailscale_login() -> Result<Value> {
    let started = command(&["tailscale", "up", "--timeout=2s"], None, 5);
    let data: Value = serde_json::from_str(&command(&["tailscale", "status", "--json"], None, 8)?)
        .map_err(|e| e.to_string())?;
    let mut result = status();
    if data["BackendState"] == "Running" {
        return Ok(result);
    }
    let url = text(&data, "AuthURL");
    if valid_auth_url(url) {
        result["authUrl"] = json!(url);
        return Ok(result);
    }
    if !url.is_empty() {
        return Err("Tailscale returned an unsupported sign-in address".into());
    }
    started?;
    Err("Tailscale has not provided a sign-in page. Try again.".into())
}

fn mullvad_login(request: &Value) -> Result<()> {
    let account = text(request, "account");
    if account.len() != 16 || !account.bytes().all(|c| c.is_ascii_digit()) {
        return Err("Enter a 16-digit Mullvad account number".into());
    }
    command(
        &["mullvad", "account", "login"],
        Some(&format!("{account}\n")),
        30,
    )
    .map_err(|error| error.replace(account, "[account number]"))?;
    Ok(())
}
fn mullvad_location(request: &Value) -> Result<()> {
    let country = text(request, "country");
    if country != "any" && (country.len() != 2 || !country.bytes().all(|c| c.is_ascii_lowercase()))
    {
        return Err("Choose a valid country".into());
    }
    command(&["mullvad", "relay", "set", "location", country], None, 8)?;
    Ok(())
}
fn exit_node(request: &Value) -> Result<()> {
    let id = request["id"].as_str().ok_or("Invalid exit node")?;
    if !id.is_empty()
        && !tailscale_status()["exitNodes"]
            .as_array()
            .is_some_and(|nodes| nodes.iter().any(|node| node["id"] == id))
    {
        return Err("That exit node is no longer available".into());
    }
    let flag = format!("--exit-node={id}");
    tailscale_action(&["set", &flag])?;
    Ok(())
}
fn perform(request: &Value) -> Result<Value> {
    let action = request["action"].as_str().unwrap_or("status");
    match action {
        "status" => return Ok(status()),
        "mullvad-connect" | "mullvad-disconnect" | "mullvad-login" | "mullvad-location" => {
            mullvad_action(action, request)?
        }
        "tailscale-exit" => exit_node(request)?,
        "tailscale-login" => return tailscale_login(),
        "tailscale-connect" => tailscale_action(&["up"])?,
        "tailscale-disconnect" => tailscale_action(&["down"])?,
        _ => return Err("Unknown VPN action".into()),
    }
    Ok(status())
}
fn main() {
    let mut input = String::new();
    let result = std::io::stdin()
        .read_line(&mut input)
        .map_err(|e| e.to_string())
        .and_then(|_| serde_json::from_str::<Value>(&input).map_err(|e| e.to_string()))
        .and_then(|request| {
            if request.is_object() {
                perform(&request)
            } else {
                Err("Invalid request".into())
            }
        });
    println!(
        "{}",
        match result {
            Ok(value) => value,
            Err(error) => json!({"error":error}),
        }
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authentication_urls_are_first_party_https_only() {
        assert!(valid_auth_url("https://login.tailscale.com/a/example_123"));
        for url in [
            "http://login.tailscale.com/a/abc",
            "https://login.tailscale.com.evil/a/abc",
            "file:///etc/passwd",
            "https://login.tailscale.com/a/",
            "https://login.tailscale.com/a/abc?redirect=evil",
            "https://login.tailscale.com/a/abc\n",
        ] {
            assert!(!valid_auth_url(url));
        }
    }
    #[test]
    fn rejects_invalid_actions_before_side_effects() {
        for request in [
            json!({"action":"mullvad-login","account":"123"}),
            json!({"action":"mullvad-location","country":"gb;rm"}),
            json!({"action":"unknown"}),
        ] {
            assert!(perform(&request).is_err());
        }
    }
}
fn mullvad_action(action: &str, request: &Value) -> Result<()> {
    match action {
        "mullvad-connect" => {
            command(&["mullvad", "connect"], None, 30)?;
        }
        "mullvad-disconnect" => {
            command(&["mullvad", "disconnect"], None, 30)?;
        }

        "mullvad-login" => mullvad_login(request)?,
        "mullvad-location" => mullvad_location(request)?,

        _ => return Err("Unknown VPN action".into()),
    }
    Ok(())
}
