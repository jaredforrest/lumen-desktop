use std::{collections::BTreeMap, env, ffi::OsString, io::{self, Write}, os::unix::{ffi::OsStrExt, process::CommandExt},
    process::Command};
use serde_json::Value;

type Environment = BTreeMap<OsString, OsString>;

fn timing(phase: &str) {
    if env::var_os("LUMEN_SHELL_STARTUP_TIMING").as_deref() != Some(std::ffi::OsStr::new("1")) { return; }
    let mut stamp = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: stamp is a writable timespec for this monotonic startup sample.
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut stamp) } == 0 {
        eprintln!("lumen-shell-startup phase={phase} monotonic_us={}",
            stamp.tv_sec * 1_000_000 + stamp.tv_nsec / 1_000);
    }
}

fn configure(mut environment: Environment, capabilities: Option<&Value>) -> Environment {
    for (property, variable) in [
        ("native_window_actions", "LUMEN_NATIVE_WINDOW_ACTIONS"),
        ("native_window_controls", "LUMEN_NATIVE_WINDOW_CONTROLS"),
        ("compositor_effects", "LUMEN_COMPOSITOR_EFFECTS"),
    ] {
        let enabled = capabilities.and_then(|v| v.get(property)).and_then(Value::as_bool) == Some(true);
        environment.insert(variable.into(), if enabled { "1" } else { "0" }.into());
    }
    for (prefix, target) in [
        ("LUMEN_LAUNCH_QT_PLUGIN_PREFIX", "QT_PLUGIN_PATH"),
        ("LUMEN_LAUNCH_QML_IMPORT_PREFIX", "QML_IMPORT_PATH"),
    ] {
        if let Some(mut value) = environment.remove(std::ffi::OsStr::new(prefix)) {
            value.push(":");
            value.push(environment.get(std::ffi::OsStr::new(target)).cloned().unwrap_or_default());
            environment.insert(target.into(), value);
        }
    }
    environment.remove(std::ffi::OsStr::new("LUMEN_SWAY_STARTUP"));
    environment.remove(std::ffi::OsStr::new("NO_AT_BRIDGE"));
    environment.remove(std::ffi::OsStr::new("GTK_A11Y"));
    environment
}

// Sway can publish its three static feature flags before serving IPC.
// A different socket or an incomplete handoff must use get_version.
fn startup_caps(socket: &std::ffi::OsStr, hint: &str) -> Option<Value> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let (identity, flags) = hint.rsplit_once(':')?;
    let metadata = std::fs::symlink_metadata(socket).ok()?;
    if !metadata.file_type().is_socket() || identity != format!("{}:{}", metadata.dev(), metadata.ino()) {
        return None;
    }
    let [actions, controls, effects] = *flags.as_bytes() else { return None };
    if !flags.bytes().all(|v| matches!(v, b'0' | b'1')) { return None; }
    Some(serde_json::json!({
        "native_window_actions": actions == b'1',
        "native_window_controls": controls == b'1',
        "compositor_effects": effects == b'1',
    }))
}

fn main() -> io::Result<()> {
    timing("entry");
    let socket = env::var_os("SWAYSOCK").filter(|v| !v.is_empty());
    let hint = env::var("LUMEN_SWAY_STARTUP").ok();
    let early = socket.as_deref().zip(hint.as_deref()).and_then(|(s, h)| startup_caps(s, h));
    if early.is_some() { timing("capabilities-inherited"); }
    let capabilities = early.or_else(|| {
        socket?;
        Command::new(env!("LUMEN_SHELL_SWAYMSG")).args(["-t", "get_version", "-r"]).output().ok()
            .filter(|v| v.status.success() && v.stdout.len() <= 65_536)
            .and_then(|v| serde_json::from_slice::<Value>(&v.stdout).ok())
    });
    timing("capabilities-ready");
    let environment = configure(env::vars_os().collect(), capabilities.as_ref());
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if args.first().is_some_and(|v| v == "--print-env0") {
        let mut output = io::stdout().lock();
        for (key, value) in environment {
            output.write_all(key.as_bytes())?;
            output.write_all(b"=")?;
            output.write_all(value.as_bytes())?;
            output.write_all(b"\0")?;
        }
        return Ok(());
    }
    timing("exec");
    Err(Command::new(env!("LUMEN_SHELL_QUICKSHELL"))
        .args(["--no-duplicate", "--path", env!("LUMEN_SHELL_ASSETS")]).args(args)
        .env_clear().envs(environment).exec())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_caps_require_the_matching_socket_and_complete_flags() {
        use std::os::unix::{fs::MetadataExt, net::UnixListener};
        let path = env::temp_dir().join(format!("shell-{}.sock", std::process::id()));
        let listener = UnixListener::bind(&path).unwrap();
        let meta = path.metadata().unwrap();
        let identity = format!("{}:{}", meta.dev(), meta.ino());
        let read = |flags| startup_caps(path.as_os_str(), &format!("{identity}:{flags}"));
        let caps = read("101").unwrap();
        assert_eq!(caps, serde_json::json!({"native_window_actions":true,"native_window_controls":false,
                    "compositor_effects":true}));
        for invalid in ["", "10", "1110", "10x", "1:1"] { assert!(read(invalid).is_none()); }
        std::fs::remove_file(&path).unwrap();
        assert!(read("111").is_none());
        let _other = UnixListener::bind(&path).unwrap();
        assert!(read("111").is_none());
        drop(listener);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn capabilities_accept_only_actual_booleans_and_reset_inherited_flags() {
        let inherited = BTreeMap::from([("LUMEN_NATIVE_WINDOW_ACTIONS".into(), "1".into())]);
        let caps = serde_json::json!({"native_window_actions":"true", "native_window_controls":true,
                "compositor_effects":1});
        let configured = configure(inherited, Some(&caps));
        for (key, value) in [("LUMEN_NATIVE_WINDOW_ACTIONS","0"),("LUMEN_NATIVE_WINDOW_CONTROLS","1"),
            ("LUMEN_COMPOSITOR_EFFECTS","0")] {
            assert_eq!(configured.get(&OsString::from(key)), Some(&OsString::from(value)));
        }
        assert_eq!(configure(Environment::new(), None).get(&OsString::from("LUMEN_NATIVE_WINDOW_CONTROLS")),
            Some(&OsString::from("0")));
    }
    #[test]
    fn prefixes_preserve_inherited_paths_and_accessibility_is_enabled() {
        let input = BTreeMap::from([
            ("LUMEN_LAUNCH_QT_PLUGIN_PREFIX".into(), "/theme:/multimedia".into()),
            ("QT_PLUGIN_PATH".into(), "/inherited".into()),
            ("LUMEN_LAUNCH_QML_IMPORT_PREFIX".into(), "/qml".into()),
            ("NO_AT_BRIDGE".into(), "1".into()), ("GTK_A11Y".into(), "none".into()),
            ("UNRELATED".into(), "preserved".into()),
        ]);
        let configured = configure(input, None);
        for (key, value) in [("QT_PLUGIN_PATH","/theme:/multimedia:/inherited"),("QML_IMPORT_PATH","/qml:"),
            ("UNRELATED","preserved")] {
            assert_eq!(configured.get(&OsString::from(key)), Some(&OsString::from(value)));
        }
        for key in ["NO_AT_BRIDGE","GTK_A11Y","LUMEN_LAUNCH_QT_PLUGIN_PREFIX","LUMEN_LAUNCH_QML_IMPORT_PREFIX"] {
            assert!(!configured.contains_key(&OsString::from(key))); }
    }
}
