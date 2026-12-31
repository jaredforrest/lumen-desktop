use super::{
    Child, Command, PathBuf, SystemTime, UNIX_EPOCH, Value, env, fs, json, process,
    symlink,
};
pub(super) fn fake_settings() -> ! {
    let args: Vec<String> = env::args().skip(1).collect();
    let path = env::var("LUMEN_NIX_SETTINGS_ACTIVE").unwrap();
    let mut value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    if args.first().is_some_and(|arg| arg == "set") {
        assert_eq!(args[1], "notifications");
        value["notifications"] = serde_json::from_str(&args[2]).unwrap();
        fs::write(path, value.to_string()).unwrap();
    }
    println!("{value}");
    process::exit(0)
}

pub(super) struct Fixture {
    pub(super) root: PathBuf,
    settings: PathBuf,
    binary: PathBuf,
}
impl Fixture {
    pub(super) fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("lumen-notifications-{}-{nonce}", process::id()));
        fs::create_dir(&root).unwrap();
        let settings = root.join("settings.json");
        fs::write(
            &settings,
            json!({"notifications":{"policies":{},"preview":"never"}}).to_string(),
        )
        .unwrap();
        let binary = root.join("lumen-nix-settings");
        symlink(env::current_exe().unwrap(), &binary).unwrap();
        Self {
            root,
            settings,
            binary,
        }
    }
    pub(super) fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_lumen-notifications"));
        command
            .env("LUMEN_NIX_SETTINGS_BIN", &self.binary)
            .env("LUMEN_NIX_SETTINGS_ACTIVE", &self.settings)
            .env("LUMEN_NOTIFICATION_STATE", self.root.join("state"))
            .env("SWAYSOCK", self.root.join("ipc.sock"));
        command
    }
    pub(super) fn set_preview(&self, preview: &str) {
        let mut data: Value = serde_json::from_slice(&fs::read(&self.settings).unwrap()).unwrap();
        data["notifications"]["preview"] = json!(preview);
        fs::write(&self.settings, data.to_string()).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
pub(super) struct Service(pub(super) Child);
impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
