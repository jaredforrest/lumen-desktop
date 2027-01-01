//! Launch a new fixture session with a single, named transcript.
#[path = "new_session.rs"]
mod new_session;

use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

pub fn spawn(mut command: Command, path: PathBuf, pipe: bool) -> io::Result<Child> {
    let log = File::create(path)?;
    command.stdout(log.try_clone()?).stderr(log);
    if pipe {
        command.stdin(Stdio::piped());
    }
    new_session::configure(&mut command);
    command.spawn()
}
