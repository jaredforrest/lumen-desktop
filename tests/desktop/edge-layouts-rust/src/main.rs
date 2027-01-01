//! Private native edge-tiling previews, commits, and pointer-constraint acceptance.
use lumen_application_isolation::provenance::{FrozenSource, generated};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
const WAIT_SECS: u64 = 10;
const POLL_MS: u64 = 30;
const SUITE: &str = "Edge layouts";
const COMMAND_TIMEOUT: &str = "5s";
#[path = "../../fixture-support/input_children.rs"]
mod input_children;
use input_children::{call, first_file, wait};
const TRIM_OUTPUT: bool = true;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
use support::{expected_rect, f, flag, frame_rect, i, id};
#[derive(Clone)]
struct Options {
    sway: PathBuf,
    pointer: PathBuf,
    keyboard: PathBuf,
    lock: PathBuf,
    quickshell: Option<PathBuf>,
    constraint: Option<PathBuf>,
    output: PathBuf,
    private: Option<PathBuf>,
    effects: bool,
    constraints_only: bool,
    inside: bool,
    fontconfig: PathBuf,
    software_driver: Option<PathBuf>,
    parent_namespaces: Option<Value>,
}
use arguments::options;
use environment::{environment, immutable_file, namespaces, program};
use outer::outer;
use private::private_session;
struct Children(Vec<Child>);
use support::find_node;
struct Subscriber {
    stream: UnixStream,
    buffer: Vec<u8>,
    events: Vec<Value>,
}
struct Fixture<'a> {
    options: &'a Options,
    values: BTreeMap<String, String>,
    swaymsg: PathBuf,
    foot: PathBuf,
    grim: PathBuf,
    children: Children,
    subscriber: Subscriber,
    pointer: usize,
    subject_app: String,
    cid: i64,
}
fn full_drag_suite(fixture: &mut Fixture<'_>) -> Result<(Option<Value>, Option<Value>)> {
    if fixture.options.constraints_only {
        fixture.ipc(&format!("[con_id={}] kill", fixture.cid))?;
        wait("original subject closure", || {
            Ok(fixture.window()?.is_none().then_some(()))
        })?;
        return Ok((None, None));
    }
    let (original, begin, preview) = edge::preview(fixture)?;
    edge::leave(fixture, &original, begin, &preview)?;
    edge::commit(fixture, &preview)?;
    let (other_id, other_box) = edge::bystander(fixture)?;
    corners::exercise(fixture, other_id, &other_box)?;
    preferences::modifiers(fixture)?;
    let second = preferences::second_output(fixture)?;
    preferences::gap(fixture)?;
    overview::exercise(fixture)?;
    interruption::lock(fixture)?;
    interruption::close(fixture, other_id, &other_box)?;
    Ok((Some(preview), Some(second)))
}
fn constraint_suite(fixture: &mut Fixture<'_>) -> Result<Vec<String>> {
    let mut checked = Vec::new();
    let Some(client_program) = &fixture.options.constraint else {
        return Ok(checked);
    };
    let client_program = client_program.clone();
    fixture.motion(0.0, 0.0)?;
    fixture.subject_app = "constraint-test".into();
    for kind in ["fixed", "bounded", "free"] {
        let (client, original) = constraints::launch(fixture, &client_program, kind)?;
        if kind != "free" {
            constraints::limited(fixture, kind, client, &original)?;
        } else {
            for (command, active) in [("l", "locked"), ("c", "confined")] {
                let (original, log) = pointer::activate(fixture, kind, client, command, active)?;
                pointer::drag(fixture, &original, active)?;
                pointer::verify_motion(active, &log)?;
                fixture.children.send(client, "u")?;
                fixture.collect(200)?;
            }
            pointer::released(fixture)?;
        }
        checked.push(kind.to_owned());
        constraints::close(fixture, client)?;
    }
    Ok(checked)
}
fn run(options: &Options) -> Result<()> {
    let mut fixture = Fixture::new(options)?;
    let (preview, second) = full_drag_suite(&mut fixture)?;
    let checked = constraint_suite(&mut fixture)?;
    let report = json!({
        "passed":true,
        "fullDragSuite":!options.constraints_only,
        "constraints":checked,
        "events":fixture.subscriber.events,
        "capturedID":fixture.cid,
        "preview":preview,
        "secondOutput":second,
        "effects":options.effects,
    });
    fs::write(
        options.output.join("result.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    if options.constraints_only {
        println!(
            "PASS native fixed/bounded sizes, pointer lock/confinement and released-constraint drag"
        );
    } else {
        println!(
            "PASS native drag preview/leave/cancel/commit/restore/modifiers/top arbitration/lock and client constraints"
        );
    }
    Ok(())
}
fn main() {
    let result = (|| -> Result<()> {
        let options = options()?;
        if options.private.is_some() {
            run(&options)
        } else if options.inside {
            private_session(&options)
        } else {
            outer(&options)
        }
    })();
    if let Err(error) = result {
        eprintln!("Edge layouts fixture failed: {error}");
        std::process::exit(1);
    }
}
mod arguments;
mod bounded;
mod children;
mod commands;
mod constraints;
mod corners;
mod edge;
mod environment;
mod events;
mod interruption;
mod outer;
mod overview;
mod pointer;
mod preferences;
mod private;
mod startup;
mod support;

#[path = "../../fixture-support/new_session.rs"]
mod new_session;
