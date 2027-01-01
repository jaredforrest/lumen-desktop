//! Stable physical US evdev keyboard events for isolated native shortcuts.
use crate::{Result, error as fail};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

mod keys;
pub use keys::{Event, special, text_events};
use keys::{modifier, plain};
#[cfg(test)]
mod keymap_contract;
include!("../../browser-workflows-rust/src/keyboard/transport.rs");
