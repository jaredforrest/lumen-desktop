//! Native two-output widget catalogue and crash recovery acceptance.
#[path = "../../fixture-support/controls/child_group.rs"]
mod child_group;
#[path = "../../fixture-support/logged_process.rs"]
mod logged_process;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use two_output::*;
struct Options {
    output: PathBuf,
    source: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    theme: String,
    effects: bool,
    inside: bool,
}
struct Managed(Child);
impl Managed {
    fn stop(&mut self) {
        child_group::stop(&mut self.0, Duration::from_secs(4));
    }
    fn kill(&mut self) {
        if child_group::signal(&mut self.0, libc::SIGKILL) {
            let _ = self.0.wait();
        }
    }
}
struct Fixture {
    options: Options,
    env: BTreeMap<String, String>,
    runtime: PathBuf,
    qml: PathBuf,
    processes: Vec<Managed>,
    pointer: Option<usize>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for child in self.processes.iter_mut().rev() {
            child.stop();
        }
    }
}
type Identity = (Value, Value);
use checks::run;
use geometry::*;
const POLL_MS: u64 = 50;
fn main() -> Result<()> {
    let options = Options::parse()?;
    if options.inside {
        run(options)
    } else {
        private_session("lwc", "Private widget fixture failed")
    }
}
mod checks;
mod clock;
mod driver;
mod editor;
mod geometry;
mod recovery;
mod session;
mod setup;
#[path = "../../fixture-support/shell_assets.rs"]
mod shell_assets;
#[path = "../../fixture-support/two_output.rs"]
mod two_output;
