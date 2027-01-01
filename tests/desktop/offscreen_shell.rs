//! Run a standalone QML fixture with a private home and software display.
#[path = "offscreen_environment.rs"]
mod environment;
use std::path::Path;
use std::process::{Command, Output};
use std::io;

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

pub fn run(command: &mut Command, root: &Path, polls: u32) -> io::Result<Output> {
    environment::configure(command, root, true)?;
    let mut child = command.spawn()?;
    environment::poll_exit(&mut child, polls)?;
    unsafe {
        kill(-(child.id() as i32), 9);
    }
    child.wait_with_output()
}
