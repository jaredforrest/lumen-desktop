//! Captured personal-Trash confirmation. All inspection is relative to opened directories.
use crate::{JobResult, python_json, trash_root, unquote_path};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::ffi::{CString, OsStr};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

const MAX_ITEMS: usize = 1000;
const MAX_NODES: usize = 4096;
const MAX_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_DEPTH: usize = 64;
const MAX_MANIFEST_BYTES: usize = 4 * 1024 * 1024;
const MAX_JOURNAL_BYTES: usize = 32 * 1024 * 1024;
const MAX_PUBLIC_BYTES: usize = 1024 * 1024;
const MAX_ERROR_BYTES: usize = 1024;
const PREPARE_SECONDS: u64 = 2;
const DELETE_SECONDS: u64 = 5;
const CONFIRM_SECONDS: u64 = 120;
const PUBLIC_ENVELOPE_BYTES: usize = 128;

mod descriptors;
use descriptors::name;
pub(crate) use descriptors::{
    bounded_names, directory, identity, mkdir_at, mount_id, observed, open_at, remove_at,
    rename_exact, stat_fd,
};
mod capture;
use capture::capture;
mod protocol;
use protocol::{
    bounded_public, encoded_size, error_fields, limits, selected_identity, token, token_value,
};
mod confirmation;
mod deletion;
mod journal;
mod recovery;
mod selection;
mod tree;
use tree::delete_tree;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Facts {
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    pub(crate) mode: u32,
    pub(crate) size: i64,
    pub(crate) mtime_ns: i128,
    pub(crate) ctime_ns: i128,
}

impl Facts {
    pub(crate) fn from_stat(info: &libc::stat) -> Self {
        Self {
            dev: info.st_dev,
            ino: info.st_ino,
            mode: info.st_mode,
            size: info.st_size,
            mtime_ns: info.st_mtime as i128 * 1_000_000_000 + info.st_mtime_nsec as i128,
            ctime_ns: info.st_ctime as i128 * 1_000_000_000 + info.st_ctime_nsec as i128,
        }
    }
    pub(crate) fn directory(self) -> bool {
        self.mode & libc::S_IFMT == libc::S_IFDIR
    }
    pub(crate) fn regular(self) -> bool {
        self.mode & libc::S_IFMT == libc::S_IFREG
    }
    pub(crate) fn symlink(self) -> bool {
        self.mode & libc::S_IFMT == libc::S_IFLNK
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Identity {
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    pub(crate) mode: u32,
    pub(crate) uid: u32,
    pub(crate) mount: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct TreeRow {
    path: Vec<String>,
    facts: Facts,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Captured {
    name: String,
    label: String,
    metadata: String,
    metadata_facts: Facts,
    tree: Vec<TreeRow>,
}

struct Budget {
    nodes: usize,
    bytes: u64,
    manifest_bytes: usize,
    deadline: Instant,
}

#[derive(Clone)]
struct Plan {
    items: Vec<Captured>,
    outcomes: Vec<Value>,
    roots: [Identity; 3],
    expires: Instant,
    mode: String,
}

struct Inner {
    root_identity: Option<Identity>,
    recovery_identity: Option<Identity>,
    pending: HashMap<String, Plan>,
    history: Vec<Value>,
    active: Option<String>,
}

pub struct Trash {
    root: PathBuf,
    inner: Mutex<Inner>,
    stop: AtomicBool,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
    #[cfg(test)]
    after_stage: Mutex<Option<Box<dyn Fn() -> JobResult<()> + Send>>>,
}

impl Trash {
    fn state(&self) -> JobResult<std::sync::MutexGuard<'_, Inner>> {
        self.inner
            .lock()
            .map_err(|_| "Trash state was interrupted; restart before continuing".into())
    }

    pub fn status(&self) -> JobResult<Value> {
        let inner = self.state()?;
        bounded_public(Self::status_payload(
            &inner.history,
            inner.active.is_some(),
            None,
        ))
    }

    pub fn cancel(&self, value: &Value) -> JobResult<Value> {
        let token = token_value(value)?;
        self.state()?.pending.remove(token);
        Ok(json!({"cancelled":true}))
    }

    pub fn inspect(&self, value: &Value) -> JobResult<Value> {
        let token = token_value(value)?;
        let inner = self.state()?;
        let operation = inner
            .history
            .iter()
            .find(|entry| entry["id"] == token)
            .ok_or("Trash operation is no longer in the retained journal")?;
        bounded_public(json!({"operation":operation}))
    }

    pub fn stop(&self) -> JobResult<Value> {
        self.stop.store(true, Ordering::SeqCst);
        self.status()
    }

    pub fn busy(&self) -> bool {
        self.state().map_or(true, |inner| inner.active.is_some())
    }

    pub fn close(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self
            .worker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests;
