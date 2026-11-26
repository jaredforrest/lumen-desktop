//! Persisted edits and explicit history retirement through the installed command boundary.
use serde_json::{Value, json};
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::time::{SystemTime, UNIX_EPOCH};

fn settings() -> ! {
    let args: Vec<String> = env::args().skip(1).collect();
    let path = env::var("FAKE_SETTINGS").unwrap();
    let mut value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    if args.first().is_some_and(|arg| arg == "patch") {
        let section = &args[1];
        let patch: Value = serde_json::from_str(&args[2]).unwrap();
        for (key, field) in patch.as_object().unwrap() { value[section][key] = field.clone(); }
        fs::write(path, &value.to_string()).unwrap();
    }
    println!("{value}");
    process::exit(0)
}
fn history() -> ! {
    let mut request = String::new(); std::io::stdin().read_to_string(&mut request).unwrap();
    fs::write(env::var("FAKE_HISTORY_LOG").unwrap(), request).unwrap();
    process::exit(0)
}

struct Fixture { root: PathBuf, state: PathBuf, settings: PathBuf, history: PathBuf, path: String }
impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = env::temp_dir().join(format!("lumen-appearance-{}-{nonce}", process::id()));
        fs::create_dir(&root).unwrap();
        let settings = root.join("settings.json");
        fs::write(&settings, json!({
            "appearance":{"textScale":1,"mode":"auto","accent":"blue","iconAppearance":"auto",
                "switchToAppSpace":true,"dockMagnification":true,"reduceMotion":false,
                "reduceTransparency":false,"scrollbars":"auto","increaseContrast":false,
                "sidebarIconSize":"medium","dockPins":null,"dockRecentApps":true,
                "dockIndicators":true,"dockFolders":[],"dockPosition":"bottom","dockAutoHide":false,
                "dockSize":48,"dockFiles":[]},
            "search":{"queryHistory":true,"disabledProviders":[]},
            "notifications":{"preview":"always","policies":{}},
            "controlCentre":{"order":["wifi","bluetooth","sharing","media","displays","appearance","focus","brightness","sound"],"hidden":[]},
            "menuBar":{"order":["battery","sound","focus","search","controls"],"visibility":"desktop"},
            "windows":{"tileMargins":true,"tileGap":8,"titlebarDoubleClick":"fill"},
            "desktop":{"showFiles":false,"fileSort":"name","fileDescending":false}
        }).to_string()).unwrap();
        let executable = env::current_exe().unwrap();
        for name in ["lumen-nix-settings", "lumen-search-history"] { symlink(&executable, root.join(name)).unwrap(); }
        let path = format!("{}:{}", root.display(), env::var("PATH").unwrap());
        let state = root.join("state");
        let history = root.join("history.json");
        Self { root, state, settings, history, path }
    }
    fn appearance(&self, args: &[&str]) -> (bool, Value) {
        let output = Command::new(env!("CARGO_BIN_EXE_lumen-appearance"))
            .args(["--no-desktop", "--state-dir", self.state.to_str().unwrap(), "--at", "2026-06-21T12:00:00+01:00"])
            .args(args)
            .env("PATH", &self.path).env("FAKE_SETTINGS", &self.settings)
            .env("FAKE_HISTORY_LOG", &self.history).env("XDG_STATE_HOME", self.root.join("xdg-state"))
            .output().unwrap();
        let reply = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
        (output.status.success(), reply)
    }
}
impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.root); } }

fn main() {
    let command = env::args().next().unwrap();
    let name = Path::new(&command).file_name().unwrap().to_str().unwrap();
    if ["nmcli", "ip", "curl"].contains(&name) {
        let mut log = fs::OpenOptions::new().create(true).append(true)
            .open(env::var_os("FAKE_LOCATION_LOG").unwrap()).unwrap();
        writeln!(log, "{name}").unwrap();
        print!("{}", env::var(format!("FAKE_{}", name.to_uppercase())).unwrap());
        process::exit(if name == "curl" { env::var("FAKE_CURL_EXIT").unwrap().parse().unwrap() } else { 0 });
    }
    if ["gsettings", "swaymsg"].contains(&name) {
        let mut log = fs::OpenOptions::new().create(true).append(true)
            .open(env::var_os("FAKE_DESKTOP_LOG").unwrap()).unwrap();
        writeln!(log, "{name} {}", env::args().skip(1).collect::<Vec<_>>().join(" ")).unwrap();
        if name == "swaymsg" { println!("{{}}"); }
        return;
    }
    let program = env::args().next().unwrap();
    if let Some(name) = Path::new(&program).file_name().and_then(|name| name.to_str()) {
        match name { "lumen-nix-settings" => settings(), "lumen-search-history" => history(), _ => {} }
    }
    let location = Fixture::new();
    for name in ["nmcli", "ip", "curl"] {
        symlink(env::current_exe().unwrap(), location.root.join(name)).unwrap();
    }
    let log = location.root.join("location.log");
    for (connectivity, route, response, curl_exit, success, calls) in [
        ("none", "[]", "", "0", true, "nmcli\n"),
        ("portal", "[]", "", "0", true, "nmcli\n"),
        ("full", "[]", "", "0", false, "nmcli\nip\n"),
        ("full", r#"[{"dev":"wlp2s0"}]"#, "", "28", false, "nmcli\nip\ncurl\n"),
        ("full", r#"[{"dev":"wlp2s0"}]"#, "invalid", "0", false, "nmcli\nip\ncurl\n"),
        ("full", r#"[{"dev":"tun0"}]"#, "", "0", true, "nmcli\nip\n"),
    ] {
        fs::write(&log, "").unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_lumen-location"))
            .env("PATH", &location.root).env("FAKE_LOCATION_LOG", &log)
            .env("FAKE_NMCLI", connectivity).env("FAKE_IP", route)
            .env("FAKE_CURL", response).env("FAKE_CURL_EXIT", curl_exit)
            .output().unwrap();
        assert_eq!(output.status.success(), success, "{}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(fs::read_to_string(&log).unwrap(), calls);
    }
    let refresh = Fixture::new();
    for name in ["gsettings", "swaymsg"] {
        symlink(env::current_exe().unwrap(), refresh.root.join(name)).unwrap();
    }
    let log = refresh.root.join("desktop.log");
    let run_refresh = || Command::new(env!("CARGO_BIN_EXE_lumen-appearance"))
        .args(["--state-dir", refresh.state.to_str().unwrap(), "--at", "2026-03-31T12:00:00Z"])
        .env("FAKE_SETTINGS", &refresh.settings)
        .env("LUMEN_NIX_SETTINGS_BIN", refresh.root.join("lumen-nix-settings"))
        .env("LUMEN_APPEARANCE_DIR", &refresh.state)
        .env("FAKE_DESKTOP_LOG", &log)
        .env("PATH", format!("{}:{}", refresh.root.display(), env::var("PATH").unwrap()))
        .env_remove("SWAYSOCK").output().unwrap();
    assert!(run_refresh().status.success());
    let first = fs::read(&log).unwrap();
    assert!(!first.is_empty());
    assert!(run_refresh().status.success());
    assert_eq!(fs::read(&log).unwrap(), first, "Unchanged refresh sent compositor or theme commands");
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
    let mut prefs: Value = serde_json::from_slice(&fs::read(&refresh.settings).unwrap()).unwrap();
    prefs["appearance"]["mode"] = json!("black");
    fs::write(&refresh.settings, prefs.to_string()).unwrap();
    assert!(run_refresh().status.success());
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.contains("color-scheme prefer-dark"));
    assert!(calls.contains("gtk-theme WhiteSur-Dark"));
    assert!(!calls.contains("prefer-black"));
    let fixture = Fixture::new();
    let (success, reply) = fixture.appearance(&["--set", "accent", "\"green\""]);
    assert!(success, "{reply}");
    assert_eq!(reply["preferences"]["accent"], "green");
    assert_eq!(reply["appearance"]["mode"], "light");
    assert_eq!(reply["windowsPreferences"]["groupWindowMode"],"all_together");
    let state: Value = serde_json::from_slice(&fs::read(fixture.state.join("appearance.json")).unwrap()).unwrap();
    assert_eq!(state["palette"], reply["appearance"]["palette"]);
    assert!(!fs::read_to_string(fixture.state.join("launcher.rasi")).unwrap().contains("@accent@"));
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

    let fixture = Fixture::new();
    let (success,reply) = fixture.appearance(&["--set-windows","groupWindowMode","\"one_at_a_time\""]);
    assert!(success,"{reply}");
    assert_eq!(reply["windowsPreferences"]["groupWindowMode"],"one_at_a_time");
    let (success,reopened) = fixture.appearance(&["--settings"]);
    assert!(success,"{reopened}");
    assert_eq!(reopened["windowsPreferences"]["groupWindowMode"],"one_at_a_time");
    for invalid in ["true","12","null","\"one_at_a_time; kill\"","\"ONE_AT_A_TIME\""] {
        let before=fs::read(&fixture.settings).unwrap();
        let (success,reply)=fixture.appearance(&["--set-windows","groupWindowMode",invalid]);
        assert!(!success,"Accepted invalid group presentation: {reply}");
        assert!(reply.get("error").is_some());
        assert_eq!(fs::read(&fixture.settings).unwrap(),before,"Invalid transaction changed persisted settings");
    }
}
