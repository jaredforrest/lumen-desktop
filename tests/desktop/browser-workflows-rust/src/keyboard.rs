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

#[path = "keyboard/keys.rs"]
mod keys;
pub use keys::{special, text_events};
pub type Event = (&'static str, u32, u32);
use keys::{modifier, plain};

include!("keyboard/transport.rs");
