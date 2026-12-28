//! Send local folders from desktop entries to the shell's Files IPC.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

struct Options {
    quickshell: Option<OsString>,
    ipc_command: Option<OsString>,
    shell: Option<OsString>,
    folders: Vec<OsString>,
}

fn parse_args() -> Result<Options, String> {
    let mut input = env::args_os().skip(1);
    let mut options = Options {
        quickshell: None,
        ipc_command: None,
        shell: None,
        folders: Vec::new(),
    };
    let mut folders = false;
    while let Some(arg) = input.next() {
        if folders {
            options.folders.push(arg);
            continue;
        }
        match arg.to_str() {
            Some("--") => folders = true,
            Some("--quickshell") => {
                options.quickshell = Some(input.next().ok_or("--quickshell needs a value")?)
            }
            Some("--ipc-command") => {
                options.ipc_command = Some(input.next().ok_or("--ipc-command needs a value")?)
            }
            Some("--shell") => options.shell = Some(input.next().ok_or("--shell needs a value")?),
            Some(value) if value.starts_with('-') => {
                return Err(format!("unrecognized argument: {value}"));
            }
            _ => {
                folders = true;
                options.folders.push(arg);
            }
        }
    }
    if options.ipc_command.is_none() && (options.quickshell.is_none() || options.shell.is_none()) {
        return Err("--ipc-command or --quickshell with --shell is required".into());
    }
    Ok(options)
}

mod paths;
use paths::directory_path;
fn dispatch(options: Options) -> Result<i32, String> {
    // Validate every argument before sending the first IPC request.
    let paths: Vec<PathBuf> = if options.folders.is_empty() {
        vec![PathBuf::new()]
    } else {
        options
            .folders
            .iter()
            .map(|value| directory_path(value))
            .collect::<Result<_, _>>()?
    };
    for (index, path) in paths.iter().enumerate() {
        let (program, mut args): (&OsStr, Vec<OsString>) =
            if let Some(command) = options.ipc_command.as_deref() {
                (command, vec!["call".into(), "desktop".into()])
            } else {
                (
                    options.quickshell.as_deref().expect("validated arguments"),
                    vec![
                        "-p".into(),
                        options.shell.clone().expect("validated arguments"),
                        "ipc".into(),
                        "call".into(),
                        "desktop".into(),
                    ],
                )
            };
        args.push(if index == 0 { "files" } else { "filesNew" }.into());
        args.push(path.as_os_str().to_os_string());
        let mut child = Command::new(program)
            .args(args)
            .spawn()
            .map_err(|error| error.to_string())?;
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
                break status;
            }
            if start.elapsed() >= Duration::from_secs(10) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("IPC command timed out".into());
            }
            thread::sleep(Duration::from_millis(10));
        };
        if !status.success() {
            return Ok(status.code().filter(|code| *code > 0).unwrap_or(1));
        }
    }
    Ok(0)
}

fn main() -> ExitCode {
    match parse_args().and_then(dispatch) {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(error) => {
            eprintln!("Files could not open folder: {error}");
            ExitCode::from(2)
        }
    }
}
