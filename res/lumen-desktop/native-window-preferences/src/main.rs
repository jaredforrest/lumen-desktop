//! Apply declared window appearance only while the owning application is stopped.
use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process,
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, String>;

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("Invalid preferences path")?)
        .map_err(|e| e.to_string())?;
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temporary = path.with_extension(format!("tmp-{}-{unique}", process::id()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&temporary, path).map_err(|e| e.to_string())
    })();
    let _ = fs::remove_file(&temporary);
    result
}

fn update(path: &Path, key: &str, value: &Value) -> Result<()> {
    let mut data: Value = if path.exists() {
        serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?
    } else {
        json!({})
    };
    let mut target = data
        .as_object_mut()
        .ok_or("Expected an application preferences object")?;
    let mut parts = key.split('.').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            if target.get(part) == Some(value) {
                return Ok(());
            }
            target.insert(part.into(), value.clone());
            return write_atomic(path, data.to_string().as_bytes());
        }
        target = target
            .entry(part)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or("Expected a window preferences object")?;
    }
    Err("Invalid appearance key".into())
}

fn hostname() -> Result<String> {
    fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_owned())
        .map_err(|e| e.to_string())
}

fn running(root: &Path) -> bool {
    let lock = root.join("SingletonLock");
    let Ok(target) = fs::read_link(&lock) else {
        return lock.exists();
    };
    let target = target.to_string_lossy();
    let Some((host, pid)) = target.rsplit_once('-') else {
        return true;
    };
    if hostname().as_deref() != Ok(host) {
        return true;
    }
    let Ok(pid) = pid.parse::<i32>() else {
        return true;
    };
    if pid < 2 {
        return true;
    }
    // SAFETY: signal zero checks process existence without delivering a signal.
    let status = unsafe { libc::kill(pid, 0) };
    status == 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

mod brave;
mod gimp;
use brave::brave;
use gimp::gimp;
fn run(app: &str, args: &[String]) -> Result<()> {
    // Inspection commands do not mutate supported application profiles.
    if ["brave", "gimp", "obsidian"].contains(&app)
        && args
            .iter()
            .any(|arg| ["--help", "-h", "--version"].contains(&arg.as_str()))
    {
        return Ok(());
    }
    let home = env::var_os("HOME").ok_or("HOME is missing")?;
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(home).join(".config"));
    match app {
        "brave" => brave(&config, args),
        "gimp" => gimp(&config, args),
        "obsidian" => {
            let root = config.join("obsidian");
            if !running(&root) {
                update(&root.join("obsidian.json"), "frame", &json!("native"))?;
            }
            Ok(())
        }
        _ => Err("Unsupported window preferences adapter".into()),
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = args
        .first()
        .ok_or("Missing application".into())
        .and_then(|app| run(app, &args[1..]));
    if let Err(error) = result {
        eprintln!("{error}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gimp::gimp_line;
    #[test]
    fn gimp_rule_recognizes_only_declared_values() {
        assert!(gimp_line("  (theme-color-scheme dark)  \n"));
        assert!(!gimp_line("(theme-color-scheme rainbow)"));
        assert!(!gimp_line("# (theme-color-scheme dark)"));
    }
    #[test]
    fn policy_is_valid_json() {
        let value: Value = serde_json::from_str(include_str!("../brave-appearance.json")).unwrap();
        assert!(value["profile"].is_object());
        assert!(value["local_state"].is_object());
    }
}
