//! Actual X11 ancestry, modal transitions, XRes ownership, and key recipients.
mod projection;
mod transfer;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn i(value: &Value, key: &str) -> Result<i64> {
    value[key]
        .as_i64()
        .ok_or_else(|| fail(format!("Missing integer {key}: {value}")))
}
fn digest(data: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(data))
}
fn file_hash(path: &Path) -> Result<String> {
    Ok(digest(fs::read(path)?))
}
struct Options {
    sway: PathBuf,
    client: PathBuf,
    keyboard: PathBuf,
    xwayland: PathBuf,
    output: PathBuf,
    egl_vendor: Option<PathBuf>,
    effects: bool,
    without_xres: bool,
    projection: bool,
    projection_groups: bool,
    transfer: bool,
    inside: bool,
    run: bool,
    parent_net: Option<String>,
    revision: Option<String>,
}
use cli::options;
fn immutable(path: &Path) -> Result<PathBuf> {
    let value = fs::canonicalize(path)?;
    require(
        value.starts_with("/nix/store") && value.is_file(),
        "Existing immutable fixture dependency required",
    )?;
    Ok(value)
}
fn program(name: &str) -> Result<PathBuf> {
    for folder in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let path = folder.join(name);
        if path.is_file() {
            return Ok(path);
        }
    }
    Err(fail(format!("{name} unavailable in pinned PATH")))
}
use boundary::{inner, outer};
use client::Client;
use helpers::{find_node, first_file, wait, workspace_for, write_nu};
use processes::{Keyboard, Managed};
struct Fixture {
    env: BTreeMap<String, String>,
    sway: Managed,
    keyboard: Keyboard,
    clients: Vec<Client>,
    checks: Vec<&'static str>,
}
fn run(options: &Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    if options.transfer {
        transfer::run(&mut f, options)?;
    } else if options.projection {
        projection::run(&mut f, options)?;
    } else if options.without_xres {
        report::unknown_pids(&mut f)?;
        report::unknown_parent(&mut f)?;
    } else {
        normal_checks(&mut f)?;
    }
    report::final_tree(&mut f)?;
    report::shutdown(&mut f)?;
    report::renderer(options)?;
    report::receipt(options, &mut f)?;
    Ok(())
}
fn normal_checks(f: &mut Fixture) -> Result<()> {
    let parent_xid = ancestry(f)?;
    modal_cases(f, parent_xid)?;
    override_cases(f)?;
    Ok(())
}
fn main() {
    let result = options().and_then(|mut options| {
        if options.run {
            run(&options)
        } else if options.inside {
            inner(&options)
        } else {
            outer(&mut options)
        }
    });
    if let Err(error) = result {
        eprintln!("Xwayland relationship fixture: {error}");
        std::process::exit(1);
    }
}
mod ancestry;
mod boundary;
mod cli;
#[path = "../../fixture-support/controls/child_group.rs"]
mod child_group;
mod client;
mod fixture;
mod modal;
mod processes;
mod redirect;
mod report;
mod setup;

fn ancestry(f: &mut Fixture) -> Result<i64> {
    ancestry::owners(f)?;

    let parent_xid = ancestry::parent(f)?;

    ancestry::utility(f)?;

    ancestry::initial_modal(f, parent_xid)?;

    ancestry::add_modal(f)?;

    ancestry::remove_modal(f)?;

    let utility_xid = ancestry::reparent(f)?;

    ancestry::cycle(f, parent_xid, utility_xid)?;

    Ok(parent_xid)
}

fn modal_cases(f: &mut Fixture, parent_xid: i64) -> Result<()> {
    modal::siblings(f, parent_xid)?;

    modal::ambiguous(f)?;

    modal::unrelated(f)?;

    modal::reject_focus(f)?;

    modal::cross_client(f)?;

    let parent_id = modal::unmap(f, parent_xid)?;

    modal::destroy(f, parent_id)?;

    Ok(())
}

fn override_cases(f: &mut Fixture) -> Result<()> {
    redirect::map(f)?;

    redirect::manage(f)?;

    let (owner, partner) = redirect::create_pair(f)?;

    let owner_xid = redirect::map_modal(f, owner)?;

    redirect::restore(f, owner, partner)?;

    redirect::repeat(f, owner, partner, owner_xid)?;

    Ok(())
}
mod helpers;
