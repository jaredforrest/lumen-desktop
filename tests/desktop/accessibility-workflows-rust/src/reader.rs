//! Real Orca speech and input over owned installed controls in a disposable namespace.
use super::*;
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
type Reference = (String, String);
fn hash(path: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}
fn scan_xml(orca: &Path) -> Result<PathBuf> {
    for version in fs::read_dir(orca.join("share/gsettings-schemas"))? {
        let schemas = version?.path().join("glib-2.0/schemas");
        if !schemas.is_dir() {
            continue;
        }
        for item in fs::read_dir(schemas)? {
            let path = item?.path();
            if path.extension().is_some_and(|v| v == "xml") {
                return Ok(path);
            }
        }
    }
    Err(fail("Orca GSettings schema missing"))
}
struct ReaderTools {
    tool: PathBuf,
    orca: PathBuf,
    dispatcher: PathBuf,
    schema_compiler: PathBuf,
    reader_command: Option<PathBuf>,
    lock_client: Option<PathBuf>,
}
impl Harness {
    pub(super) fn screen_reader_input(&mut self) -> Result<()> {
        let live = Path::new(&format!("/run/user/{}/at-spi/bus_0", unsafe {
            libc::getuid()
        }))
        .to_path_buf();
        let live_before = fs::metadata(&live).ok().map(|v| v.ino());
        let tools = self.reader_tools()?;
        let ReaderTools {
            tool,
            orca,
            reader_command,
            lock_client,
            ..
        } = &tools;
        let source = self.setup_accessibility()?;
        let (events, event_stop, event_handle) = self.capture_events()?;
        let (speech, fixture) = self.install_reader(&tools, &source)?;
        let (orca_pid, _session, protocol) = self.run_reader(orca, &speech, &fixture)?;
        let mut checks =
            self.exercise_input(tool, reader_command, lock_client, &fixture, &protocol)?;
        self.finish_reader(
            ReaderRun {
                live: &live,
                live_before: &live_before,
                tool,
                fixture: &fixture,
                protocol: &protocol,
            },
            Capture {
                events: &events,
                event_stop: &event_stop,
                event_handle,
            },
            orca_pid,
            &mut checks,
        )?;
        Ok(())
    }
}
mod commands;
mod compositor;
mod controls;
mod events;
mod launch;
mod lock;
mod modal;
mod providers;
mod results;
mod runtime;
mod speech;
mod transport;
mod workflows;

#[derive(Clone, Copy)]
struct ReaderRun<'a> {
    live: &'a Path,
    live_before: &'a Option<u64>,
    tool: &'a Path,
    fixture: &'a Path,
    protocol: &'a Path,
}
struct Capture<'a> {
    events: &'a Arc<Mutex<Vec<Value>>>,
    event_stop: &'a Arc<AtomicBool>,
    event_handle: thread::JoinHandle<()>,
}
struct Transcript<'a> {
    utterances: &'a [String],
    ordered: &'a [&'static str; 9],
    positions: &'a [usize],
    captured: &'a [Value],
}

struct CommandTools<'a> {
    tool: &'a Path,
    reader_command: &'a Option<PathBuf>,
    lock_client: &'a Option<PathBuf>,
    protocol: &'a Path,
}
