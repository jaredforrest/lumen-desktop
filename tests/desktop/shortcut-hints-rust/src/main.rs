//! Installed shortcut registry, physical dispatch, and painted hint acceptance.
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

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}

struct Options {
    launcher: PathBuf,
    fixtures: PathBuf,
    sway: PathBuf,
    keyboard: PathBuf,
    output: PathBuf,
    effects: bool,
    fontconfig: Option<PathBuf>,
    software_driver: Option<PathBuf>,
    source_revision: Option<String>,
    inside: bool,
}
struct Children(Vec<Child>);
struct Keyboard {
    index: usize,
    log: PathBuf,
    serial: u32,
}
type Environment = BTreeMap<String, String>;
use checks::inner;
use copy_assets::{call, copy_tree};
use driver::*;
use options::options;
use process::*;
use session::outer;
const FIXTURE_PROVIDERS: &str = "lumen-fixture-providers";
fn main() {
    let result = options().and_then(|options| {
        if options.inside {
            inner(&options)
        } else {
            outer(&options)
        }
    });
    if let Err(error) = result {
        eprintln!("shortcut hints: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_runtime_is_absolute_private_and_accepts_real_unix_sockets() {
        let root = tempfile::Builder::new()
            .prefix("lsh-")
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir_in("/tmp")
            .unwrap();
        let second = second_session_runtime(root.path()).unwrap();
        assert!(second.is_absolute());
        assert_eq!(second.parent(), Some(root.path()));
        assert_eq!(
            fs::metadata(&second).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let _wayland = std::os::unix::net::UnixListener::bind(second.join("wayland-0")).unwrap();
        let _ipc =
            std::os::unix::net::UnixListener::bind(second.join("sway-ipc.1000.1234567.sock"))
                .unwrap();
        assert!(second_session_runtime(Path::new("relative-artifacts")).is_err());
    }
}
mod checks;
mod dispatch;
mod driver;
mod environment;
mod epoch;
mod options;
mod process;
use wayland_sockets::{first_match, first_wayland};
#[path = "../../fixture-support/copy_assets.rs"]
mod copy_assets;
#[path = "../../fixture-support/wayland_sockets.rs"]
mod wayland_sockets;

mod rebind;
mod session;
mod startup;
