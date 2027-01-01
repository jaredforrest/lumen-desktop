//! Stable physical US evdev keyboard events for isolated native shortcuts.
use crate::{Result, fail};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};
pub type Event = (&'static str, u32, u32);
use codes::{modifier, plain};
pub use codes::text_events;

// F10 is a browser-only shortcut.
pub fn special(name: &str) -> Option<u32> {
    match name {
        "F10" => None,
        _ => codes::special(name),
    }
}
include!("../../browser-workflows-rust/src/keyboard/transport.rs");
#[path = "../../browser-workflows-rust/src/keyboard/keys.rs"]
mod codes;
