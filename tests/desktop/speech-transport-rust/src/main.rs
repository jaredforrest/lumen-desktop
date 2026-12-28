//! Actual Speech Dispatcher transport acceptance on a private Unix socket.
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt, symlink};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}

fn arguments() -> Result<(PathBuf, PathBuf, PathBuf)> {
    let mut dispatcher = None;
    let mut source = None;
    let mut output = None;
    let mut args = env::args_os().skip(1);
    while let Some(key) = args.next() {
        let value = PathBuf::from(args.next().ok_or("Missing option value")?);
        match key.to_str() {
            Some("--dispatcher") => dispatcher = Some(value),
            Some("--dispatcher-source") => source = Some(value),
            Some("--output") => output = Some(value),
            _ => return Err(fail("Unknown speech fixture option")),
        }
    }
    Ok((
        dispatcher.ok_or("Missing dispatcher")?,
        source.ok_or("Missing dispatcher source")?,
        output.ok_or("Missing output")?,
    ))
}

struct RuntimeLease {
    identity: Value,
    armed: bool,
}
impl RuntimeLease {
    fn adopt(runtime: tempfile::TempDir) -> Result<Self> {
        let info = fs::symlink_metadata(runtime.path())?;
        let identity = json!({"path": runtime.path(), "device": info.dev(), "inode": info.ino(), "uid": info.uid()});
        let _ = runtime.keep();
        Ok(Self {
            identity,
            armed: true,
        })
    }
    fn release(mut self) {
        self.armed = false;
    }
}
impl Drop for RuntimeLease {
    fn drop(&mut self) {
        if self.armed {
            if let Err(error) = retire_runtime(&self.identity) {
                eprintln!("speech runtime retained: {error}");
            }
        }
    }
}

// A failed diagnostic write or signal must still reap the exact owned child.
struct OwnedChild(Child);
impl std::ops::Deref for OwnedChild {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.0
    }
}
impl std::ops::DerefMut for OwnedChild {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.0
    }
}
impl Drop for OwnedChild {
    fn drop(&mut self) {
        match self.0.try_wait() {
            Ok(None) => {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
            Ok(Some(_)) => {}
            Err(error) => eprintln!(
                "speech child status unavailable; not signaling an unverified PID: {error}"
            ),
        }
    }
}

mod proof;
use proof::*;
mod runtime;
use runtime::*;
mod messages;
use messages::*;
mod utility;
use utility::*;
mod ssip;
use ssip::*;
mod dispatcher;
use dispatcher::*;
fn main() {
    if let Err(error) = main_inner() {
        eprintln!("speech transport: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests;
