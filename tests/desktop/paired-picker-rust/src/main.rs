//! Real paired-window menu and chooser acceptance in a private compositor.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}

struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    keyboard: PathBuf,
    assets: PathBuf,
    output: PathBuf,
    private: Option<PathBuf>,
}
struct Children(Vec<Child>);
type Environment = BTreeMap<String, String>;
use desktop::*;
use environment::*;
use process::*;
use session::*;
use setup::run;
struct Picker<'a> {
    quickshell: &'a Path,
    fixture: &'a Path,
    values: &'a Environment,
    swaymsg: &'a Path,
}
fn main() {
    let result = (|| -> Result<()> {
        let options = options()?;
        if options.private.is_some() {
            run(&options)
        } else {
            outer(&options)
        }
    })();
    if let Err(error) = result {
        eprintln!("Paired picker fixture failed: {error}");
        std::process::exit(1);
    }
}
mod checks;
mod desktop;
mod environment;
#[path = "../../fixture-support/isolated_session.rs"]
mod isolated;
use isolated::first_file;
mod process;
mod returning;
mod session;
mod setup;
