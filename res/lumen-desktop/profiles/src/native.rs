//! Keep native working state private while Nix remains the preference authority.

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, symlink};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type ProfileResult<T> = Result<T, String>;
static CHILD_PID: AtomicI32 = AtomicI32::new(0);

mod data;
mod ini;
mod preferences;
mod projection;
mod session;
mod smoke;

use data::{atomic, load, merge, object, partition};
use ini::{ini_read, ini_write};
use session::process_profile;
use smoke::smoke;
struct Bridge {
    app: String,
    policies: Value,
    fields: Value,
    cache_fields: Value,
    profile: PathBuf,
    state: PathBuf,
    cache: PathBuf,
}

fn home() -> ProfileResult<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME is missing".into())
}

fn xdg(name: &str, fallback: &str) -> ProfileResult<PathBuf> {
    Ok(env::var_os(name)
        .map(PathBuf::from)
        .unwrap_or(home()?.join(fallback)))
}

fn runtime() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })))
}

fn active_policies(app: &str) -> ProfileResult<Value> {
    let path = env::var_os("LUMEN_PROFILE_ACTIVE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/etc/nix/desktop-settings.json"));
    let compiled = load(&path)?;
    let policy = &compiled["applicationPreferences"][app];
    object(policy)?;
    Ok(policy.clone())
}

fn configured_bridge(app: &str) -> ProfileResult<Bridge> {
    let policies = active_policies(app)?;
    let fields = load(Path::new(
        &env::var("LUMEN_PROFILE_STATE_FIELDS")
            .map_err(|_| "LUMEN_PROFILE_STATE_FIELDS is missing")?,
    ))?[app]
        .clone();
    object(&fields)?;
    let cache_fields = load(Path::new(
        &env::var("LUMEN_PROFILE_CACHE_FIELDS")
            .map_err(|_| "LUMEN_PROFILE_CACHE_FIELDS is missing")?,
    ))?[app]
        .clone();
    let cache_fields = if cache_fields.is_null() {
        json!({})
    } else {
        cache_fields
    };
    let profile = if app == "prism" {
        xdg("XDG_DATA_HOME", ".local/share")?.join("PrismLauncher")
    } else {
        xdg("XDG_CONFIG_HOME", ".config")?.join(app)
    };
    let bridge = Bridge::new(
        app,
        policies,
        fields,
        projection::Roots {
            profile,
            state: xdg("XDG_STATE_HOME", ".local/state")?.join("lumen-desktop/apps"),
            cache: xdg("XDG_CACHE_HOME", ".cache")?.join("lumen-desktop/profiles"),
        },
        cache_fields,
    );

    Ok(bridge)
}
fn run() -> ProfileResult<i32> {
    let mut args = env::args().skip(1);
    let app = args.next().ok_or("Missing application")?;
    if app == "smoke" {
        return smoke();
    }
    let binary = args.next().ok_or("Missing application binary")?;
    if !["wordcraft", "gridcraft", "deckcraft", "prism"].contains(&app.as_str()) {
        return Err("Unsupported native profile".into());
    }
    let args: Vec<String> = args.collect();
    if args
        .iter()
        .any(|arg| ["--version", "--help", "-h"].contains(&arg.as_str()))
        || env::var_os(format!("{}_NO_PREFS", app.to_uppercase())).is_some()
    {
        let error = Command::new(&binary).args(&args).exec();
        return Err(error.to_string());
    }
    let bridge = configured_bridge(&app)?;
    let runtime = runtime();
    let lockfile = runtime.join(format!("lumen-profile-{app}.lock"));
    let registry = runtime.join(format!("lumen-profile-{app}.json"));
    process_profile(&bridge, &registry, &lockfile, &binary, &args)
}

fn main() {
    match run() {
        Ok(status) => std::process::exit(status),
        Err(error) => {
            eprintln!("Native profile separation: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests;
