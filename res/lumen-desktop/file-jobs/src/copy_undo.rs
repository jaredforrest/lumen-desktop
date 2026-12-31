//! Bounded, recoverable Undo for exact outputs created by Copy.
//! No payload is recursively unlinked, including on cancellation or recovery failure.
use crate::trash::{self, Facts, Identity};
use crate::{JobResult, quote_path, trash_root, unix_date, uuid};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    ffi::{CStr, CString, OsStr},
    fs::{self, File},
    io::{Read, Write},
    os::fd::{AsRawFd, IntoRawFd},
    os::unix::{ffi::OsStrExt, fs::DirBuilderExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

mod claim;
mod evidence;
mod inspection;
use claim::Claim;
use inspection::manifest;

pub const MAX_NODES: usize = 4096;
pub const MAX_DEPTH: usize = 64;
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 1024 * 1024;
const SECONDS: u64 = 2;
#[derive(Clone, Debug, Eq, PartialEq)]
struct Row {
    path: Vec<String>,
    facts: Facts,
    uid: u32,
    gid: u32,
    digest: Option<[u8; 32]>,
}
#[derive(Clone)]
pub struct Record {
    parent: PathBuf,
    identity: Identity,
    name: String,
    manifest: Vec<Row>,
}
pub enum Outcome {
    Complete(PathBuf),
    Refused(String),
    Preserved {
        path: Option<PathBuf>,
        error: String,
    },
}
struct Budget {
    nodes: usize,
    bytes: u64,
    manifest: usize,
    deadline: Instant,
}
impl Budget {
    fn new() -> Self {
        Self {
            nodes: 0,
            bytes: 0,
            manifest: 2,
            deadline: Instant::now() + Duration::from_secs(SECONDS),
        }
    }
    fn check(&self) -> JobResult<()> {
        if self.nodes > MAX_NODES
            || self.bytes > MAX_BYTES
            || self.manifest > MAX_MANIFEST_BYTES
            || Instant::now() > self.deadline
        {
            return Err("Copy Undo exceeds its 4096-item, 64-level, 64 MiB, 1 MiB manifest or cooperative 2-second \
                inspection limit".into());
        }
        Ok(())
    }
}
fn message(error: impl ToString) -> String {
    error.to_string()
}
fn same_after_rename(expected: &[Row], actual: &[Row]) -> bool {
    expected.len() == actual.len()
        && expected
            .iter()
            .zip(actual)
            .enumerate()
            .all(|(index, (a, b))| {
                let mut a = a.clone();
                if index == 0 {
                    a.facts.ctime_ns = b.facts.ctime_ns;
                }
                a == *b
            })
}
impl Record {
    pub fn capture(destination: &Path) -> JobResult<Self> {
        let parent = fs::canonicalize(
            destination
                .parent()
                .ok_or("Copy destination has no parent")?,
        )
        .map_err(message)?;
        let name = destination
            .file_name()
            .and_then(OsStr::to_str)
            .filter(|name| !name.is_empty() && !name.chars().any(char::is_control))
            .ok_or("Copy Undo requires a supported local name")?
            .to_owned();
        let folder = trash::directory(libc::AT_FDCWD, parent.as_os_str(), false)?;
        let identity = trash::identity(&folder)?;
        let manifest = manifest(&folder, &name, identity.mount)?;
        if trash::identity(&folder)? != identity {
            return Err("Copy destination parent changed".into());
        }
        Ok(Self {
            parent,
            identity,
            name,
            manifest,
        })
    }
    pub fn for_publication(staging: &Path, destination: &Path) -> JobResult<Self> {
        let mut record = Self::capture(staging)?;
        let parent = fs::canonicalize(
            destination
                .parent()
                .ok_or("Copy destination has no parent")?,
        )
        .map_err(message)?;
        let folder = trash::directory(libc::AT_FDCWD, parent.as_os_str(), false)?;
        let identity = trash::identity(&folder)?;
        if identity.mount != record.identity.mount || identity.dev != record.identity.dev {
            return Err("Copy Undo publication crosses a volume".into());
        }
        record.parent = parent;
        record.identity = identity;
        record.name = destination
            .file_name()
            .and_then(OsStr::to_str)
            .filter(|name| !name.is_empty() && !name.chars().any(char::is_control))
            .ok_or("Unsupported Copy Undo name")?
            .to_owned();
        Ok(record)
    }
    pub fn published(mut self) -> JobResult<Self> {
        let parent = trash::directory(libc::AT_FDCWD, self.parent.as_os_str(), false)?;
        if trash::identity(&parent)? != self.identity {
            return Err("Copy destination parent changed during publication".into());
        }
        let actual = manifest(&parent, &self.name, self.identity.mount)?;
        if !same_after_rename(&self.manifest, &actual) {
            return Err("Published copy changed before its Undo record was accepted".into());
        }
        self.manifest = actual;
        Ok(self)
    }
    pub fn label(&self) -> String {
        format!("Undo Copy of “{}”", self.name)
    }
    pub fn undo(
        &self,
        admit: impl Fn() -> JobResult<()>,
        report: impl Fn(&Path, &str) -> JobResult<()>,
    ) -> Outcome {
        match trash_root() {
            Ok(root) => self.undo_inner(root, |_| Ok(()), admit, report),
            Err(error) => Outcome::Refused(error),
        }
    }
    fn undo_inner(
        &self,
        root_path: PathBuf,
        after_claim: impl FnOnce(&Path) -> JobResult<()>,
        admit: impl Fn() -> JobResult<()>,
        report: impl Fn(&Path, &str) -> JobResult<()>,
    ) -> Outcome {
        Claim::begin(self, root_path, &admit)
            .and_then(|claim| claim.execute(after_claim, admit, report))
            .unwrap_or_else(Outcome::Refused)
    }
}
#[cfg(test)]
mod tests;
