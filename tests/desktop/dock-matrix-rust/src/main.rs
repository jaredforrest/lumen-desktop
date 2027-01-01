//! Private native Dock geometry, edge reveal, and input acceptance.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
const WAIT_SECS: u64 = 8;
const POLL_MS: u64 = 50;
const SUITE: &str = "Dock fixture";
const COMMAND_TIMEOUT: &str = "5s";
#[path = "../../fixture-support/input_children.rs"]
mod input_children;
use input_children::{call, first_file, wait};
const TRIM_OUTPUT: bool = false;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
struct Options {
    sway: PathBuf,
    pointer: PathBuf,
    assets: PathBuf,
    output: PathBuf,
    inside: bool,
}
fn options() -> Result<Options> {
    let mut sway = None;
    let mut pointer = None;
    let mut assets = None;
    let mut output = None;
    let mut inside = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--sway") => sway = Some(PathBuf::from(args.next().ok_or("Missing Sway path")?)),
            Some("--pointer") => {
                pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer path")?))
            }
            Some("--assets") => {
                assets = Some(PathBuf::from(args.next().ok_or("Missing assets path")?))
            }
            Some("--output") => {
                output = Some(PathBuf::from(args.next().ok_or("Missing output path")?))
            }
            Some("--inside") => inside = true,
            _ => return Err(fail("Unknown Dock matrix option")),
        }
    }
    Ok(Options {
        sway: sway.ok_or("--sway required")?,
        pointer: pointer.ok_or("--pointer required")?,
        assets: assets.ok_or("--assets required")?,
        output: output.ok_or("--output required")?,
        inside,
    })
}
fn program(name: &str) -> Result<PathBuf> {
    for folder in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let path = folder.join(name);
        if path.is_file() {
            return Ok(path);
        }
    }
    Err(fail(format!("{name} missing from pinned PATH")))
}
use session::{environment, outer};
struct Children(Vec<Child>);

use controls::{ipc, move_pointer, number, status};
fn inside(options: &Options) -> Result<()> {
    let private = tempfile::Builder::new().prefix("lumen-dock-").tempdir()?;
    fs::set_permissions(private.path(), fs::Permissions::from_mode(0o700))?;
    let mut values = setup::private_env(&private)?;
    let output = &options.output;
    let (fixture, sway_config) = setup::assets(options, &private, output)?;
    let qs = program("quickshell")?;
    let swaymsg = program("swaymsg")?;
    let grim = program("grim")?;
    let mut children = Children(Vec::new());
    setup::compositor(
        options,
        &private,
        &mut values,
        (output, &sway_config),
        &mut children,
    )?;
    let pointer_index = setup::launch(options, &values, output, (&fixture, &qs), &mut children)?;
    let mut geometry = Vec::new();
    matrix::Dock {
        values: &values,
        output,
        fixture: &fixture,
        qs: &qs,
        swaymsg: &swaymsg,
        grim: &grim,
        children: &mut children,
        pointer_index,
    }
    .check_positions(&mut geometry)?;
    fs::write(
        output.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"geometry":geometry,"positions":["bottom","left","right"],"sizes":[32,48,72],
                    "edgeRevealChecks":3}),
        )?,
    )?;
    println!("PASS Dock edge placement, size, input and automatic hiding");
    Ok(())
}
fn main() {
    let result = (|| -> Result<()> {
        let options = options()?;
        if options.inside {
            inside(&options)
        } else {
            outer(&options)
        }
    })();
    if let Err(error) = result {
        eprintln!("Dock matrix fixture failed: {error}");
        std::process::exit(1);
    }
}
mod children;
mod controls;
mod matrix;
mod session;
mod setup;
