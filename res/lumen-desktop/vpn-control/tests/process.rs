use serde_json::{Value, json};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{self, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "process/client.rs"]
mod client;
use client::client;
fn call(root: &Path, request: Value) -> Value {
    let mut process = Command::new(env!("CARGO_BIN_EXE_lumen-vpn-control"))
        .env(
            "PATH",
            format!("{}:{}", root.display(), env::var("PATH").unwrap()),
        )
        .env("VPN_FIXTURE_LOG", root.join("calls.jsonl"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(process.stdin.take().unwrap(), "{request}").unwrap();
    let output = process.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn records(path: &Path) -> Vec<Vec<String>> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn main() {
    let invoked = env::args().next().unwrap();
    let name = Path::new(&invoked).file_name().unwrap().to_str().unwrap();
    if name == "mullvad" || name == "tailscale" {
        client(name);
        return;
    }
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = env::temp_dir().join(format!("lumen-vpn-test-{}-{unique}", process::id()));
    fs::create_dir(&root).unwrap();
    let self_binary = env::current_exe().unwrap();
    symlink(&self_binary, root.join("mullvad")).unwrap();
    symlink(&self_binary, root.join("tailscale")).unwrap();
    let log = root.join("calls.jsonl");

    check_status(&root);
    check_actions(&root, &log);
    check_login(&root, &log);
    fs::remove_dir_all(root).unwrap();
}
fn check_status(root: &Path) {
    let state = call(root, json!({"action":"status"}));
    assert_eq!(state["mullvad"]["state"], "connected");
    assert_eq!(state["mullvad"]["location"], "London, United Kingdom");
    assert_eq!(state["mullvad"]["account"], true);
    assert_eq!(state["mullvad"]["expires"], "2026-11-18");
    assert!(!state.to_string().contains("1234567890123456"));
    assert!(
        !state["mullvad"]["location"]
            .as_str()
            .unwrap()
            .contains("private")
    );
    assert_eq!(state["tailscale"]["online"], true);
    assert_eq!(state["tailscale"]["peers"], 1);
    assert_eq!(
        state["tailscale"]["exitNodes"],
        json!([{"id":"node-1","name":"london.private.test"}])
    );
}
fn check_actions(root: &Path, log: &Path) {
    let before = records(log);
    for request in [
        json!({"action":"mullvad-location","country":"gb;rm"}),
        json!({"action":"mullvad-login","account":"123"}),
        json!({"action":"arbitrary-command"}),
    ] {
        assert!(call(root, request).get("error").is_some());
    }
    assert_eq!(records(log), before);
    assert!(
        call(root, json!({"action":"tailscale-exit","id":"unlisted"}))
            .get("error")
            .is_some()
    );
    assert!(
        !records(log)
            .iter()
            .any(|row| row.iter().any(|value| value == "set"))
    );
    assert_eq!(
        call(root, json!({"action":"mullvad-connect"}))["mullvad"]["state"],
        "connected"
    );
    assert_eq!(
        call(root, json!({"action":"tailscale-exit","id":"node-1"}))["tailscale"]["online"],
        true
    );
    assert!(records(log).contains(&vec![
        "tailscale".into(),
        "set".into(),
        "--exit-node=node-1".into()
    ]));
}
fn check_login(root: &Path, log: &Path) {
    let secret = "1234567890123456";
    let answer = call(root, json!({"action":"mullvad-login","account":secret}));
    assert!(answer.get("error").is_some() && !answer.to_string().contains(secret));
    fs::write(root.join("scenario"), "login").unwrap();
    let login = call(root, json!({"action":"tailscale-login"}));
    assert_eq!(
        login["authUrl"],
        "https://login.tailscale.com/a/fixture_token"
    );
    assert!(root.join("login-started").exists());
    assert!(
        call(root, json!({"action":"status"}))
            .get("authUrl")
            .is_none(),
        "Polling must not reopen the browser"
    );
    assert!(!records(log).iter().any(|row| row[0] == "pkexec"));
    fs::write(root.join("scenario"), "unsafe").unwrap();
    let unsafe_result = call(root, json!({"action":"tailscale-login"}));
    assert!(unsafe_result.get("error").is_some() && unsafe_result.get("authUrl").is_none());
    fs::write(root.join("scenario"), "denied").unwrap();
    assert_eq!(
        call(root, json!({"action":"tailscale-login"}))["error"],
        "Access denied"
    );
}
