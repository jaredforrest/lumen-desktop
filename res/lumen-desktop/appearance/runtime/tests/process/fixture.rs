use super::{
    Command, PathBuf, Read, SystemTime, UNIX_EPOCH, Value, env, fs, json, process, symlink,
};
pub(super) fn settings() -> ! {
    let args: Vec<String> = env::args().skip(1).collect();
    let path = env::var("FAKE_SETTINGS").unwrap();
    let mut value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    if args.first().is_some_and(|arg| arg == "patch") {
        let section = &args[1];
        let patch: Value = serde_json::from_str(&args[2]).unwrap();
        for (key, field) in patch.as_object().unwrap() {
            value[section][key] = field.clone();
        }
        fs::write(path, &value.to_string()).unwrap();
    }
    println!("{value}");
    process::exit(0)
}
pub(super) fn history() -> ! {
    let mut request = String::new();
    std::io::stdin().read_to_string(&mut request).unwrap();
    fs::write(env::var("FAKE_HISTORY_LOG").unwrap(), request).unwrap();
    process::exit(0)
}

pub(super) struct Fixture {
    pub(super) root: PathBuf,
    pub(super) state: PathBuf,
    pub(super) settings: PathBuf,
    pub(super) history: PathBuf,
    path: String,
}
impl Fixture {
    pub(super) fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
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
            "controlCentre":{"order":["wifi","bluetooth","sharing","media","displays","appearance","focus","brightness",
                    "sound"],"hidden":[]},
            "menuBar":{"order":["battery","sound","focus","search","controls"],"visibility":"desktop"},
            "windows":{"tileMargins":true,"tileGap":8,"titlebarDoubleClick":"fill"},
            "desktop":{"showFiles":false,"fileSort":"name","fileDescending":false}
        }).to_string()).unwrap();
        let executable = env::current_exe().unwrap();
        for name in ["lumen-nix-settings", "lumen-search-history"] {
            symlink(&executable, root.join(name)).unwrap();
        }
        let path = format!("{}:{}", root.display(), env::var("PATH").unwrap());
        let state = root.join("state");
        let history = root.join("history.json");
        Self {
            root,
            state,
            settings,
            history,
            path,
        }
    }
    pub(super) fn appearance(&self, args: &[&str]) -> (bool, Value) {
        let output = Command::new(env!("CARGO_BIN_EXE_lumen-appearance"))
            .args([
                "--no-desktop",
                "--state-dir",
                self.state.to_str().unwrap(),
                "--at",
                "2026-06-21T12:00:00+01:00",
            ])
            .args(args)
            .env("PATH", &self.path)
            .env("FAKE_SETTINGS", &self.settings)
            .env("FAKE_HISTORY_LOG", &self.history)
            .env("XDG_STATE_HOME", self.root.join("xdg-state"))
            .output()
            .unwrap();
        let reply = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
        (output.status.success(), reply)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub(super) fn check_location() {
    let location = Fixture::new();
    for name in ["nmcli", "ip", "curl"] {
        symlink(env::current_exe().unwrap(), location.root.join(name)).unwrap();
    }
    let log = location.root.join("location.log");
    for (connectivity, route, response, curl_exit, success, calls) in [
        ("none", "[]", "", "0", true, "nmcli\n"),
        ("portal", "[]", "", "0", true, "nmcli\n"),
        ("full", "[]", "", "0", false, "nmcli\nip\n"),
        (
            "full",
            r#"[{"dev":"wlp2s0"}]"#,
            "",
            "28",
            false,
            "nmcli\nip\ncurl\n",
        ),
        (
            "full",
            r#"[{"dev":"wlp2s0"}]"#,
            "invalid",
            "0",
            false,
            "nmcli\nip\ncurl\n",
        ),
        ("full", r#"[{"dev":"tun0"}]"#, "", "0", true, "nmcli\nip\n"),
    ] {
        fs::write(&log, "").unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_lumen-location"))
            .env("PATH", &location.root)
            .env("FAKE_LOCATION_LOG", &log)
            .env("FAKE_NMCLI", connectivity)
            .env("FAKE_IP", route)
            .env("FAKE_CURL", response)
            .env("FAKE_CURL_EXIT", curl_exit)
            .output()
            .unwrap();
        assert_eq!(
            output.status.success(),
            success,
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(fs::read_to_string(&log).unwrap(), calls);
    }
}
