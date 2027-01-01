//! Private filesystem, network and process boundary for native desktop fixtures.
use serde_json::json;
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::{CString, OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::thread;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn real_uid() -> libc::uid_t {
    // SAFETY: getuid only reads the process real UID, without arguments.
    unsafe { libc::getuid() }
}

fn effective_uid() -> libc::uid_t {
    // SAFETY: geteuid only reads the process effective UID, without arguments.
    unsafe { libc::geteuid() }
}

mod environment;
mod graphics;
mod probe;
mod sandbox;
use environment::*;
use graphics::*;
use probe::*;
use sandbox::*;
fn malformed(message: &'static str) -> Box<dyn Error> {
    message.into()
}

fn next_path(args: &mut impl Iterator<Item = OsString>, message: &'static str) -> Result<PathBuf> {
    Ok(PathBuf::from(
        args.next().ok_or_else(|| malformed(message))?,
    ))
}

fn arguments(
    mut args: impl Iterator<Item = OsString>,
) -> Result<(PathBuf, PathBuf, Policy, Vec<OsString>)> {
    let mut source = None;
    let mut output = None;
    let mut software = false;
    let mut pty = false;
    let mut ssh = false;
    let mut command = Vec::new();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--source") => source = Some(next_path(&mut args, "Missing source path")?),
            Some("--output") => output = Some(next_path(&mut args, "Missing output path")?),
            Some("--software-graphics") => software = true,
            Some("--private-pty") => pty = true,
            Some("--ssh-fixture") => ssh = true,
            Some("--") => {
                command.extend(args);
                break;
            }
            _ => return Err(malformed("Unknown isolation option")),
        }
    }
    if ssh && !pty {
        return Err(malformed("SSH fixture requires private PTY policy"));
    }
    Ok((
        source.ok_or("Missing source")?,
        output.ok_or("Missing output")?,
        Policy { software, pty, ssh },
        command,
    ))
}

fn validate(source: &Path, output: &Path) -> Result<(PathBuf, PathBuf)> {
    if effective_uid() == 0 {
        return Err(malformed("Fixture must retain a non-root identity"));
    }
    let source = fs::canonicalize(source)?;
    let output = fs::canonicalize(output)?;
    if !source.is_dir() || !output.is_dir() {
        return Err(malformed(
            "Existing source and artifact directories required",
        ));
    }
    let info = fs::metadata(&output)?;
    if info.uid() != real_uid()
        || info.mode() & 0o022 != 0
        || fs::read_dir(&output)?.next().is_some()
    {
        return Err(malformed(
            "Artifact directory must be empty and writable only by its owner",
        ));
    }
    Ok((source, output))
}

fn real_main() -> Result<i32> {
    let mut args = env::args_os().skip(1);
    match args.next().as_deref() {
        Some(value) if value == "run" => {
            let (source, output, policy, command) = arguments(args)?;
            run(&source, &output, &command, policy)
        }
        Some(value) if value == "inside-graphics" => {
            inside_graphics(args)?;
            Ok(0)
        }
        Some(value) if value == "probe" => {
            let (source, output, Policy { ssh, .. }, command) = arguments(args)?;
            if ssh {
                return Err(malformed("SSH fixture is supported by run only"));
            }
            if !command.is_empty() {
                return Err(malformed("Probe takes no child command"));
            }
            probe(&source, &output)?;
            Ok(0)
        }
        Some(value) if value == "probe-inside" => {
            let sentinel = next_path(&mut args, "Missing sentinel")?;
            let pty = args.next().as_deref() == Some(OsStr::new("true"));
            probe_inside(&sentinel, pty)?;
            Ok(0)
        }
        Some(value) if value == "nested-user-probe" => {
            // SAFETY: The standalone probe changes only its own namespace
            // with a scalar flag and exits directly after reporting success.
            if unsafe { libc::unshare(libc::CLONE_NEWUSER) } != 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(0)
        }
        _ => Err(malformed("Expected run or probe")),
    }
}

fn main() {
    match real_main() {
        Ok(code) => process::exit(code),
        Err(error) => {
            eprintln!("application isolation: {error}");
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests;
