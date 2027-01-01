//! Native pointer, keyboard, output, fullscreen, and lock corner-event acceptance.
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(value: bool, message: &str) -> Result<()> {
    if value { Ok(()) } else { Err(fail(message)) }
}

struct Options {
    sway: PathBuf,
    pointer: PathBuf,
    keyboard: PathBuf,
    lock: PathBuf,
    output: PathBuf,
    effects: bool,
    inside: bool,
}
struct Children(Vec<Child>);
struct Subscriber {
    stream: UnixStream,
    buffer: Vec<u8>,
    events: Vec<Value>,
}
struct Driver<'a> {
    pointer: &'a mut Child,
    subscriber: &'a mut Subscriber,
    envs: &'a BTreeMap<String, String>,
}
use checks::inner;
use process::*;
use session::*;
type Environment = BTreeMap<String, String>;
fn main() {
    let result = options().and_then(|options| {
        if options.inside {
            inner(&options)
        } else {
            outer(&options)
        }
    });
    if let Err(error) = result {
        eprintln!("hot corners: {error}");
        std::process::exit(1);
    }
}
mod checks;
mod driver;
mod lock;
mod pointer;
mod process;
use wayland_sockets::{first_match, first_wayland};
#[path = "../../fixture-support/wayland_sockets.rs"]
mod wayland_sockets;

mod session;
mod subscriber;
