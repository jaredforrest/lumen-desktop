//! Send local folders from desktop entries to the shell's Files IPC.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

struct Options {
    program: OsString,
    prefix: Vec<OsString>,
    folders: Vec<OsString>,
}

fn parse_args() -> Result<Options, String> {
    let mut input = env::args_os().skip(1);
    let (mut quickshell, mut ipc_command, mut shell) = (None, None, None);
    let mut paths = Vec::new();
    let mut folders = false;
    while let Some(arg) = input.next() {
        if folders {
            paths.push(arg);
            continue;
        }
        match arg.to_str() {
            Some("--") => folders = true,
            Some("--quickshell") => {
                quickshell = Some(input.next().ok_or("--quickshell needs a value")?)
            }
            Some("--ipc-command") => {
                ipc_command = Some(input.next().ok_or("--ipc-command needs a value")?)
            }
            Some("--shell") => shell = Some(input.next().ok_or("--shell needs a value")?),
            Some(value) if value.starts_with('-') => {
                return Err(format!("unrecognized argument: {value}"));
            }
            _ => {
                folders = true;
                paths.push(arg);
            }
        }
    }
    let (program, prefix) = match (ipc_command, quickshell, shell) {
        (Some(command), _, _) => (command, vec!["call".into(), "desktop".into()]),
        (None, Some(command), Some(shell)) => (
            command,
            vec![
                "-p".into(),
                shell,
                "ipc".into(),
                "call".into(),
                "desktop".into(),
            ],
        ),
        _ => return Err("--ipc-command or --quickshell with --shell is required".into()),
    };
    Ok(Options {
        program,
        prefix,
        folders: paths,
    })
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
        let mut args = options.prefix.clone();
        args.push(if index == 0 { "files" } else { "filesNew" }.into());
        args.push(path.as_os_str().to_os_string());
        let mut child = Command::new(&options.program)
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
