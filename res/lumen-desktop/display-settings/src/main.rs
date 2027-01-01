//! Validated display changes with a separate rollback process.
use serde_json::{Value, json};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type DisplayResult<T> = Result<T, String>;

fn output(program: &str, args: &[&str], seconds: u64) -> DisplayResult<Vec<u8>> {
    let result = Command::new("timeout")
        .arg(format!("{seconds}s"))
        .arg(program)
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if !result.status.success() {
        let detail = serde_json::from_slice::<Value>(&result.stdout)
            .ok()
            .and_then(|value| value["error"].as_str().map(str::to_owned));
        return Err(detail.unwrap_or_else(|| format!("{program} failed")));
    }
    Ok(result.stdout)
}

mod actions;
mod modes;
mod pending;
mod recovery;
use actions::handle;
use modes::{apply_one, identity, mode_string, output_data, setting, validate};
use pending::{atomic, confirmation_live, lock, now, pending_path, read, revert, start_guard};
use recovery::{guard, watch};
fn settings(args: &[&str]) -> DisplayResult<Value> {
    serde_json::from_slice(&output(
        "lumen-nix-settings",
        args,
        if args[0] == "read" { 120 } else { 3600 },
    )?)
    .map_err(|error| error.to_string())
}

fn main() {
    // SAFETY: umask takes a scalar mask before any private files are created.
    unsafe {
        libc::umask(0o077);
    }
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.as_slice() {
        [mode, token] if mode == "guard" => guard(token),
        [mode] if mode == "watch" => watch(),
        [] => {
            let mut line = String::new();
            let request = std::io::stdin()
                .lock()
                .read_line(&mut line)
                .map_err(|error| error.to_string())
                .and_then(|_| {
                    serde_json::from_str::<Value>(line.lines().next().unwrap_or(""))
                        .map_err(|error| error.to_string())
                })
                .and_then(|data| handle(&data));
            match request {
                Ok(value) => println!("{value}"),
                Err(error) => println!("{}", json!({"error":error})),
            }
            Ok(())
        }
        _ => Err("Unknown display settings command".into()),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_reported_mode_and_exact_identity() {
        let outputs = vec![
            json!({"name":"DP-1","active":true,"make":"Acme","model":"A","serial":"4",
            "current_mode":{"width":1920,"height":1080,"refresh":60000},
            "modes":[{"width":1920,"height":1080,"refresh":60000}],
            "scale":1,"rect":{"x":0,"y":0}}),
        ];
        let requested =
            json!({"name":"DP-1","mode":"1920x1080@60.000Hz","scale":1.25,"x":-5,"y":10});
        let accepted = validate(&requested, &outputs).unwrap();
        assert_eq!(accepted["identity"], json!(["DP-1", "Acme", "A", "4"]));
        assert_eq!(accepted["x"], -5);
        assert!(validate(&json!({"name":"DP-1","mode":"1024x768@60.000Hz"}), &outputs).is_err());
        assert!(
            validate(
                &json!({"name":"DP-1","mode":"1920x1080@60.000Hz","scale":4}),
                &outputs
            )
            .is_err()
        );
        assert!(
            validate(
                &json!({"name":"DP-1","mode":"1920x1080@60.000Hz","x":99999}),
                &outputs
            )
            .is_err()
        );
    }
    #[test]
    fn expired_confirmation_cannot_be_accepted() {
        let pending = json!({"token":"pending","deadline":100.0});
        assert!(confirmation_live(&pending, Some("pending"), 99.0));
        assert!(!confirmation_live(&pending, Some("pending"), 100.0));
        assert!(!confirmation_live(&pending, Some("other"), 99.0));
    }
}
