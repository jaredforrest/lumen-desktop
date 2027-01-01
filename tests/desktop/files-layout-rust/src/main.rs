//! Native Files tab and sidebar pointer/keyboard regression.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};
#[path = "../../fixture-support/files_session.rs"]
mod files_session;
use files_session::{Result, fail, nodes, require};
struct Options {
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    lock_client: Option<PathBuf>,
    effects: bool,
    history: bool,
    selection: bool,
    split_panes: bool,
    views: Vec<String>,
    inside: bool,
}
use arguments::options;
use process::{call, copy_tree, launcher_environment};
use sandbox::outer;
struct Children(Vec<Child>);
use support::wait;
struct Fixture {
    envs: BTreeMap<String, String>,
    qml: PathBuf,
    out: PathBuf,
    folders: BTreeMap<String, String>,
}
use support::{screenshot_has_content, tab_ids};
fn inner(options: &Options) -> Result<()> {
    let mut envs = setup::environment(options)?;
    let runtime = PathBuf::from(envs.get("XDG_RUNTIME_DIR").ok_or("Runtime missing")?);
    let folders = setup::seed(&envs)?;
    let qml = setup::assets(options, &mut envs, &folders)?;
    let (fixture, mut children) = setup::start(options, runtime, envs, qml, folders)?;
    let mut checks = Vec::new();
    let (shell, pointer) = setup::launch(options, &fixture, &mut children)?;
    if options.split_panes {
        return split_panes_inner(&fixture, &mut children, shell, pointer);
    }
    sidebar::toggle(&fixture, &mut children, &mut checks, pointer)?;
    sidebar::resize(&fixture, &mut children, &mut checks, pointer)?;
    let saved = sidebar::escape(&fixture, &mut children, &mut checks, pointer)?;
    tabs::exercise(&fixture, &mut children, &mut checks, pointer)?;
    let (node, value) = sidebar::narrow(&fixture, &mut checks, saved)?;
    sidebar::verify_paint(&fixture, &node)?;
    result::report(&fixture, &mut checks, &value)
}
use split::{split_panes_inner, split_state};
fn main() {
    let result = (|| -> Result<()> {
        let options = options()?;
        if options.inside {
            if options.history {
                history_inner(&options)
            } else if options.selection {
                selection_inner(&options)
            } else {
                inner(&options)
            }
        } else {
            outer(&options)
        }
    })();
    if let Err(error) = result {
        eprintln!("Files layout fixture failed: {error}");
        std::process::exit(1)
    }
}
use history::history_inner;
use navigation::{
    history_backend_pid, history_navigate, history_offset, history_path, history_select,
    history_wait,
};
struct SelectionFixture(Fixture);
fn selection_inner(options: &Options) -> Result<()> {
    let (mut envs, runtime) = selection_setup::environment(options)?;
    let docs = selection_setup::seed(&envs)?;
    let (assets, qml) = selection_setup::assets(options, &mut envs, &docs)?;
    let fixture = SelectionFixture(Fixture {
        envs,
        qml,
        out: options.output.clone(),
        folders: BTreeMap::new(),
    });
    let mut children = Children(Vec::new());
    let mut checks = Vec::new();
    files_session::jobs(
        "Files operations socket",
        &runtime,
        &fixture.0,
        &mut children,
    )?;
    let (socket, display) = services::compositor(options, &runtime, &fixture, &mut children)?;
    let mut fixture = fixture;
    let files_window = services::shell(&mut fixture, &mut children, &socket, &display)?;
    let pointer = services::input(options, &fixture.0, &mut children)?;
    selection_cases::exercise(
        options,
        &fixture,
        &mut children,
        &mut checks,
        selection_cases::SelectionTarget {
            window: &files_window,
            pointer,
        },
    )?;
    result::check_log(&fixture)?;
    result::selection(options, &assets, &fixture, &mut checks)
}
mod arguments;
mod band;
mod cancellation;
mod columns;
mod history;
mod history_backend;
mod history_failures;
mod history_setup;
mod history_tabs;
mod navigation;
mod preview;
mod process;
mod range;
mod refresh;
mod replay;
mod result;
mod sandbox;
mod scale;
mod selection;
mod selection_cases;
mod selection_setup;
mod services;
mod setup;
mod sidebar;
mod split;
mod support;
mod tabs;
mod viewport;
mod window;

#[path = "../../fixture-support/display/pinned.rs"]
mod pinned;
#[path = "../../fixture-support/checked_group.rs"]
mod checked_group;
