use chrono::Utc;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;

fn paths() -> (PathBuf, PathBuf) {
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    let root = data.join("calendar");
    let settings = root.join("icloud-settings");
    (root, settings)
}

fn private_write(path: &Path, content: &str) -> Result<()> {
    let parent = path.parent().ok_or("Invalid private file path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .ok_or("Invalid private file name")?
        .to_string_lossy();
    let mut temp = None;
    for attempt in 0..100 {
        let candidate = parent.join(format!(".{name}.{}.{}", std::process::id(), attempt));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&candidate)
        {
            Ok(file) => {
                temp = Some((candidate, file));
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    let (candidate, mut file) = temp.ok_or("Could not create a private temporary file")?;
    let outcome = (|| -> io::Result<()> {
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(&candidate, path)?;
        Ok(())
    })();
    if outcome.is_err() {
        let _ = fs::remove_file(&candidate);
    }
    outcome.map_err(|e| e.to_string())
}

fn configuration(root: &Path, settings: &Path, username: &str, secret_tool: &str) -> String {
    let mut output = format!(
        "[general]\nstatus_path = {}\n",
        json!(settings.join("sync-state").to_string_lossy().to_string())
    );
    let contacts = root.parent().unwrap_or(root).join("contacts/icloud");
    for (kind, storage, url, suffix, target) in [
        (
            "calendar",
            "caldav",
            "https://caldav.icloud.com/",
            ".ics",
            root.join("icloud"),
        ),
        (
            "contacts",
            "carddav",
            "https://contacts.icloud.com/",
            ".vcf",
            contacts,
        ),
    ] {
        let fetch = json!([
            "command",
            secret_tool,
            "lookup",
            "service",
            "lumen-desktop-icloud",
            "account",
            username
        ]);
        output.push_str(&format!("\n[pair icloud_{kind}]\na = \"icloud_{kind}_local\"\nb = \
            \"icloud_{kind}_remote\"\ncollections = [\"from b\"]\nconflict_resolution = \"b wins\"\nmetadata = \
            [\"displayname\"]\n\n[storage icloud_{kind}_local]\ntype = \"filesystem\"\npath = {}\nfileext = \
            \"{suffix}\"\n\n[storage icloud_{kind}_remote]\ntype = \"{storage}\"\nurl = \"{url}\"\nusername = \
            {}\npassword.fetch = {fetch}\nread_only = \
            true\n", json!(target.to_string_lossy().to_string()), json!(username)));
    }
    output
}

fn status(settings: &Path) -> Value {
    let saved: Value = fs::read_to_string(settings.join("status.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    json!({"configured": settings.join("vdirsyncer.conf").is_file(),
            "lastSuccess": saved.get("lastSuccess").and_then(Value::as_str).unwrap_or(""),
            "error": saved.get("error").and_then(Value::as_str).unwrap_or("")})
}

mod discovery;
mod keyring;
mod setup;
mod sync;
use discovery::{parse_ini, validate_local_discovery};
use setup::{setup, setup_gui};
use sync::{SyncMode, run_sync};
fn main() {
    // SAFETY: umask takes a scalar mode before creating any account files.
    unsafe {
        libc::umask(0o077);
    }
    let (root, settings) = paths();
    let action = env::args().nth(1).unwrap_or_else(|| "setup".into());
    let outcome = match action.as_str() {
        "status" => {
            println!("{}", status(&settings));
            Ok(())
        }
        "sync" => run_sync(&settings, SyncMode::Existing),
        "setup" => setup(&root, &settings),
        "setup-json" => {
            let mut input = String::new();
            let read = io::stdin().take(8193).read_to_string(&mut input);
            let result = if read.is_err() || input.len() > 8192 {
                Err("Account setup request could not be read.".to_owned())
            } else {
                serde_json::from_str::<Value>(&input)
                    .map_err(|_| "Account setup request could not be read.".to_owned())
                    .and_then(|request| setup_gui(&root, &settings, &request))
            };
            match result {
                Ok(()) => println!("{}", json!({"success":true})),
                Err(error) => {
                    println!("{}", json!({"error":error}));
                    std::process::exit(1);
                }
            }
            Ok(())
        }
        _ => Err("Usage: lumen-icloud-setup [setup|setup-json|sync|status]".into()),
    };
    if let Err(error) = outcome {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests;
