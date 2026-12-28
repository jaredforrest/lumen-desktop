//! Compile and apply the authoritative Nix desktop settings transaction.

use serde_json::{Value, json};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

type SettingsResult<T> = Result<T, String>;
const SECTIONS: [&str; 16] = [
    "applicationPreferences",
    "appearance",
    "displays",
    "textTools",
    "menuShortcuts",
    "notifications",
    "search",
    "controlCentre",
    "windows",
    "desktop",
    "menuBar",
    "inputs",
    "wallpaper",
    "screenSaver",
    "spaces",
    "shortcuts",
];

fn required_env(name: &str) -> SettingsResult<String> {
    env::var(name).map_err(|_| format!("{name} is missing"))
}

fn runtime() -> SettingsResult<PathBuf> {
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })));
    let path = base.join("lumen-nix-settings");
    if !path.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&path)
            .map_err(|error| error.to_string())?;
    }
    Ok(path)
}

fn run_command(program: &str, args: &[&str], timeout: u64) -> SettingsResult<Output> {
    Command::new("timeout")
        .arg(format!("{timeout}s"))
        .arg(program)
        .args(args)
        .output()
        .map_err(|error| format!("{program}: {error}"))
}

fn successful(program: &str, args: &[&str], timeout: u64) -> SettingsResult<Output> {
    let output = run_command(program, args, timeout)?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{program} failed: {}",
            detail
                .chars()
                .rev()
                .take(4000)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
        ));
    }
    Ok(output)
}

fn json_file(path: &Path) -> SettingsResult<Value> {
    serde_json::from_slice(&fs::read(path).map_err(|error| error.to_string())?)
        .map_err(|error| error.to_string())
}

mod bundle;
mod edit;
mod preferences;
mod repository;
mod state;
mod transaction;
use bundle::{activate, build, rebuild_system};
use edit::set;
use preferences::{merge_section, normalize_menu, normalize_settings, serialize};
use state::{asynchronous, read_settings, save_desired, sync};
use transaction::git_transaction;
fn lock() -> SettingsResult<File> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(runtime()?.join("transaction.lock"))
        .map_err(|error| error.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(file)
}

fn git(repo: &Path, args: &[&str]) -> SettingsResult<String> {
    let repo = repo.to_str().ok_or("Invalid repository path")?;
    let mut command = vec!["-C", repo];
    command.extend_from_slice(args);
    let output = run_command("git", &command, 30)?;
    if !output.status.success() {
        return Err(format!(
            "Git operation failed: {}",
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .rev()
                .take(2000)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().into())
}

fn run() -> SettingsResult<Value> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [] => read_settings(),
        [command] if command == "read" => read_settings(),
        [command] if command == "sync" => sync(),
        [command] if command == "deployment-status" || command == "retry-deployment" => {
            let deploy = required_env("LUMEN_NIX_SETTINGS_DEPLOY")?;
            let action = if command == "deployment-status" {
                "propagation-status"
            } else {
                "queue"
            };
            let output = successful(&deploy, &[action], 10)?;
            serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
        }

        _ => edit_command(&args),
    }
}
fn edit_command(args: &[String]) -> SettingsResult<Value> {
    match args {
        [command, section, value] if command == "set" => set(
            section,
            serde_json::from_str(value).map_err(|error| error.to_string())?,
            None,
            false,
            None,
        ),
        [command, section, value] if command == "patch" => set(
            section,
            serde_json::from_str(value).map_err(|error| error.to_string())?,
            None,
            true,
            None,
        ),
        [command, app, value] if command == "set-application" => set(
            "applicationPreferences",
            serde_json::from_str(value).map_err(|error| error.to_string())?,
            Some(app),
            false,
            None,
        ),
        [command, section, expected, value] if command == "compare-set" => set(
            section,
            serde_json::from_str(value).map_err(|error| error.to_string())?,
            None,
            false,
            Some(&serde_json::from_str(expected).map_err(|error| error.to_string())?),
        ),
        [command] if command == "apply" => Err(
            "Manual configuration edits require a NixOS rebuild and authenticated activation."
                .into(),
        ),
        _ => Err("Unknown Nix settings command".into()),
    }
}

fn main() {
    let output = match run() {
        Ok(value) => value,
        Err(error) => json!({"error":error}),
    };
    println!("{}", output);
    if output.get("error").is_some() {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests;
