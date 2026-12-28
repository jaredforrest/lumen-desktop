//! Screenshot, recording and Sway shortcut controls.
use serde_json::Value;
use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

type Result<T> = std::result::Result<T, String>;
const UNIT: &str = "lumen-screen-record";
mod capture;
mod options;
mod record;
mod shortcuts;
use capture::capture;
use options::{Options, parse};
use record::{record, worker};
#[cfg(test)]
use shortcuts::receive;
use shortcuts::shortcuts_watch;
fn run(program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} rejected the request"))
    }
}
fn output(program: &str, args: &[&str]) -> Result<String> {
    let result = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(format!("{program} rejected the request"));
    }
    Ok(String::from_utf8_lossy(&result.stdout).trim().to_owned())
}
fn menu(title: &str, choices: &[&str]) -> Result<Option<String>> {
    let mut command = Command::new("rofi");
    command.args(["-dmenu", "-i", "-no-custom", "-p", title]);
    if matches!(
        title,
        "Screenshot" | "Delay in seconds" | "Output" | "Display"
    ) {
        if let Some(theme) = env::var_os("LUMEN_SCREENSHOT_THEME") {
            command.arg("-theme").arg(theme);
        }
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    child
        .stdin
        .take()
        .ok_or("Rofi input unavailable")?
        .write_all(choices.join("\n").as_bytes())
        .map_err(|e| e.to_string())?;
    let answer = child.wait_with_output().map_err(|e| e.to_string())?;
    let success = answer.status.success();
    let answer = String::from_utf8_lossy(&answer.stdout).trim().to_owned();
    Ok((success && choices.contains(&answer.as_str())).then_some(answer))
}
fn notify(
    title: &str,
    body: &str,
    image: Option<&Path>,
    persistent: bool,
    replace: Option<&str>,
) -> Option<String> {
    let mut command = Command::new("notify-send");
    command.args([
        "-a",
        if title.starts_with("Screenshot ") {
            "Screenshot"
        } else {
            "Desktop Conveniences"
        },
    ]);
    if let Some(image) = image {
        command.arg("-i").arg(image);
    } else {
        command.args(["-i", "preferences-system"]);
    }
    if persistent {
        command.args(["-t", "0"]);
    }
    if let Some(id) = replace {
        command.args(["-r", id]);
    }
    command
        .arg("-p")
        .arg(title)
        .arg(body)
        .output()
        .ok()
        .map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned())
}
mod selection;
use selection::{display, focused, geometry, region, tree};
fn unique_file(folder: &Path, suffix: &str) -> Result<PathBuf> {
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let prefix = chrono::Local::now()
        .format("%Y-%m-%d_%H-%M-%S-")
        .to_string();
    let file = tempfile::Builder::new()
        .prefix(&prefix)
        .suffix(suffix)
        .tempfile_in(folder)
        .map_err(|e| e.to_string())?;
    file.into_temp_path().keep().map_err(|e| e.to_string())
}
fn private_copy(source: &Path, destination: &Path) -> Result<()> {
    let mut input = File::open(source).map_err(|e| e.to_string())?;
    let mut output = File::options()
        .write(true)
        .truncate(true)
        .open(destination)
        .map_err(|e| e.to_string())?;
    std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
    fs::set_permissions(destination, fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())?;
    Ok(())
}
fn prune(folder: &Path, maximum: usize) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut files = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "png"))
        .filter_map(|path| {
            fs::metadata(&path)
                .ok()
                .and_then(|meta| meta.modified().ok())
                .map(|time| (time, path))
        })
        .collect::<Vec<_>>();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, old) in files.into_iter().skip(maximum) {
        let _ = fs::remove_file(old);
    }
}
fn choose(option: Option<&String>, title: &str, choices: &[&str]) -> Result<Option<String>> {
    if let Some(value) = option {
        if !choices.contains(&value.as_str()) {
            return Err(format!("Invalid {title} choice"));
        }
        Ok(Some(value.clone()))
    } else {
        menu(title, choices)
    }
}
fn main_result(args: &[String]) -> Result<()> {
    let Some(command) = args.first().map(String::as_str) else {
        return Err("An action is required".into());
    };
    match command {
        "characters" => run("lumen-character-viewer", &[]),
        "shortcuts-watch" => shortcuts_watch(),
        "capture" => capture(parse(&args[1..])?),
        "record" => record(parse(&args[1..])?),
        "record-worker" => worker(args.get(1).ok_or("Missing recording path")?, &args[2..]),
        _ => Err("Unknown action".into()),
    }
}
fn main() {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    if let Err(error) = main_result(&arguments) {
        if arguments
            .first()
            .is_none_or(|action| action != "record-worker")
        {
            notify(
                if arguments.first().is_some_and(|action| action == "capture") {
                    "Screenshot failed"
                } else {
                    "Desktop action failed"
                },
                &error,
                None,
                false,
                None,
            );
        }
        eprintln!("{error}");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests;
