//! Persisted edits and explicit history retirement through the installed command boundary.
use serde_json::{Value, json};
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "process/fixture.rs"]
mod fixture;
use fixture::{Fixture, history, settings};
fn main() {
    let command = env::args().next().unwrap();
    let name = Path::new(&command).file_name().unwrap().to_str().unwrap();
    if ["nmcli", "ip", "curl"].contains(&name) {
        let mut log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(env::var_os("FAKE_LOCATION_LOG").unwrap())
            .unwrap();
        writeln!(log, "{name}").unwrap();
        print!(
            "{}",
            env::var(format!("FAKE_{}", name.to_uppercase())).unwrap()
        );
        process::exit(if name == "curl" {
            env::var("FAKE_CURL_EXIT").unwrap().parse().unwrap()
        } else {
            0
        });
    }
    if ["gsettings", "swaymsg"].contains(&name) {
        let mut log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(env::var_os("FAKE_DESKTOP_LOG").unwrap())
            .unwrap();
        writeln!(
            log,
            "{name} {}",
            env::args().skip(1).collect::<Vec<_>>().join(" ")
        )
        .unwrap();
        if name == "swaymsg" {
            println!("{{}}");
        }
        return;
    }
    let program = env::args().next().unwrap();
    if let Some(name) = Path::new(&program)
        .file_name()
        .and_then(|name| name.to_str())
    {
        match name {
            "lumen-nix-settings" => settings(),
            "lumen-search-history" => history(),
            _ => {}
        }
    }
    fixture::check_location();
    check_refresh();
    check_preferences();
    check_windows();
}
fn check_refresh() {
    let refresh = Fixture::new();
    for name in ["gsettings", "swaymsg"] {
        symlink(env::current_exe().unwrap(), refresh.root.join(name)).unwrap();
    }
    let log = refresh.root.join("desktop.log");
    let run_refresh = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_lumen-appearance"));
        command.args([
            "--state-dir",
            refresh.state.to_str().unwrap(),
            "--at",
            "2026-03-31T12:00:00Z",
        ]);
        command
            .env("FAKE_SETTINGS", &refresh.settings)
            .env(
                "LUMEN_NIX_SETTINGS_BIN",
                refresh.root.join("lumen-nix-settings"),
            )
            .env("LUMEN_APPEARANCE_DIR", &refresh.state)
            .env("FAKE_DESKTOP_LOG", &log)
            .env(
                "PATH",
                format!("{}:{}", refresh.root.display(), env::var("PATH").unwrap()),
            )
            .env_remove("SWAYSOCK")
            .output()
            .unwrap()
    };
    assert!(run_refresh().status.success());
    let first = fs::read(&log).unwrap();
    assert!(!first.is_empty());
    assert!(run_refresh().status.success());
    assert_eq!(
        fs::read(&log).unwrap(),
        first,
        "Unchanged refresh sent compositor or theme commands"
    );
    check_black();
    let mut prefs: Value = serde_json::from_slice(&fs::read(&refresh.settings).unwrap()).unwrap();
    prefs["appearance"]["mode"] = json!("black");
    fs::write(&refresh.settings, prefs.to_string()).unwrap();
    assert!(run_refresh().status.success());
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.contains("color-scheme prefer-dark"));
    assert!(calls.contains("gtk-theme WhiteSur-Dark"));
    assert!(!calls.contains("prefer-black"));
}
fn check_black() {
    let black = Fixture::new();
    let (success, reply) = black.appearance(&["--set", "mode", "\"black\""]);
    assert!(success, "{reply}");
    assert_eq!(reply["appearance"]["mode"], "black");
    assert_eq!(reply["appearance"]["palette"]["background"], "#000000");
    let (success, reopened) = black.appearance(&["--settings"]);
    assert!(success, "{reopened}");
    assert_eq!(reopened["preferences"]["mode"], "black");
    let (success, reply) = black.appearance(&["--set", "mode", "\"light\""]);
    assert!(success, "{reply}");
    assert_eq!(reply["appearance"]["mode"], "light");
}
fn check_preferences() {
    let fixture = Fixture::new();
    let (success, reply) = fixture.appearance(&["--set", "accent", "\"green\""]);
    assert!(success, "{reply}");
    assert_eq!(reply["preferences"]["accent"], "green");
    assert_eq!(reply["appearance"]["mode"], "light");
    assert_eq!(
        reply["windowsPreferences"]["groupWindowMode"],
        "all_together"
    );
    let state: Value =
        serde_json::from_slice(&fs::read(fixture.state.join("appearance.json")).unwrap()).unwrap();
    assert_eq!(state["palette"], reply["appearance"]["palette"]);
    assert!(
        !fs::read_to_string(fixture.state.join("launcher.rasi"))
            .unwrap()
            .contains("@accent@")
    );
    let settings: Value = serde_json::from_slice(&fs::read(&fixture.settings).unwrap()).unwrap();
    assert_eq!(settings["appearance"]["accent"], "green");
    let (success, reply) = fixture.appearance(&["--set-search", "queryHistory", " false "]);
    assert!(success, "{reply}");
    let request: Value = serde_json::from_slice(&fs::read(&fixture.history).unwrap()).unwrap();
    assert_eq!(request, json!({"action":"clear"}));

    let fixture = Fixture::new();
    let before = fs::read(&fixture.settings).unwrap();
    let (success, reply) = fixture.appearance(&["--set", "accent", "\"invalid\""]);
    assert!(!success);
    assert!(reply.get("error").is_some());
    assert_eq!(fs::read(&fixture.settings).unwrap(), before);
    assert!(!fixture.state.join("appearance.json").exists());
}
fn check_windows() {
    let fixture = Fixture::new();
    let (success, reply) =
        fixture.appearance(&["--set-windows", "groupWindowMode", "\"one_at_a_time\""]);
    assert!(success, "{reply}");
    assert_eq!(
        reply["windowsPreferences"]["groupWindowMode"],
        "one_at_a_time"
    );
    let (success, reopened) = fixture.appearance(&["--settings"]);
    assert!(success, "{reopened}");
    assert_eq!(
        reopened["windowsPreferences"]["groupWindowMode"],
        "one_at_a_time"
    );
    for invalid in [
        "true",
        "12",
        "null",
        "\"one_at_a_time; kill\"",
        "\"ONE_AT_A_TIME\"",
    ] {
        let before = fs::read(&fixture.settings).unwrap();
        let (success, reply) = fixture.appearance(&["--set-windows", "groupWindowMode", invalid]);
        assert!(!success, "Accepted invalid group presentation: {reply}");
        assert!(reply.get("error").is_some());
        assert_eq!(
            fs::read(&fixture.settings).unwrap(),
            before,
            "Invalid transaction changed persisted settings"
        );
    }
}
