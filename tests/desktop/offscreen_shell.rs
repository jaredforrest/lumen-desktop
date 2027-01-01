//! Run a standalone QML fixture with a private home and software display.
#[path = "offscreen_environment.rs"]
mod environment;
use std::path::Path;
use std::process::{Command, Output};
use std::io;


pub fn run(command: &mut Command, root: &Path, polls: u32) -> io::Result<Output> {
    environment::configure(command, root, true)?;
    let mut child = command.spawn()?;
    environment::finish(&mut child, polls)?;
    child.wait_with_output()
}
