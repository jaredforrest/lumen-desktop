//! Immutable preview copies with explicit UI leases and worker pins.
use std::collections::{HashMap, HashSet};
use std::fs::{self, Metadata, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

const MAX_SOURCE: u64 = 64 * 1024 * 1024;
const MAX_WORKING_SET: u64 = 128 * 1024 * 1024;

fn failure(reason: &'static str, message: &'static str) -> crate::captured::Unavailable {
    crate::captured::Unavailable { reason, message }
}

struct Lease {
    tokens: HashSet<String>,
    pins: usize,
    retired: bool,
}

struct State {
    directory: Option<PrivateDirectory>,
    copies: HashMap<String, PathBuf>,
    sizes: HashMap<String, u64>,
    references: HashMap<String, HashSet<String>>,
    leases: HashMap<String, Lease>,
    total: u64,
}

mod capture;
mod directory;
mod leases;
use directory::{PrivateDirectory, private_directory};
pub struct Snapshots<I, V>
where
    I: Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync,
    V: Fn(&Path, &str) -> Result<(), String> + Send + Sync,
{
    identity: I,
    validate: V,
    state: Mutex<State>,
    changed: Condvar,
    provider_lease: String,
    runtime: Option<PathBuf>,
}

fn token() -> Result<String, crate::captured::Unavailable> {
    let mut bytes = [0_u8; 24];
    getrandom::fill(&mut bytes)
        .map_err(|_| failure("provider_failure", "Private preview storage is unavailable"))?;
    Ok(hex::encode(bytes))
}

impl<I, V> Snapshots<I, V>
where
    I: Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync,
    V: Fn(&Path, &str) -> Result<(), String> + Send + Sync,
{
    pub fn new(identity: I, validate: V) -> Result<Self, crate::captured::Unavailable> {
        Self::new_with_runtime(
            identity,
            validate,
            std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from),
        )
    }

    pub fn new_with_runtime(
        identity: I,
        validate: V,
        runtime: Option<PathBuf>,
    ) -> Result<Self, crate::captured::Unavailable> {
        let provider_lease = token()?;
        let mut leases = HashMap::new();
        leases.insert(
            provider_lease.clone(),
            Lease {
                tokens: HashSet::new(),
                pins: 0,
                retired: false,
            },
        );
        Ok(Self {
            identity,
            validate,
            state: Mutex::new(State {
                directory: None,
                copies: HashMap::new(),
                sizes: HashMap::new(),
                references: HashMap::new(),
                leases,
                total: 0,
            }),
            changed: Condvar::new(),
            provider_lease,
            runtime,
        })
    }

    fn lock_state(&self) -> Result<std::sync::MutexGuard<'_, State>, crate::captured::Unavailable> {
        self.state.lock().map_err(|_| {
            self.changed.notify_all();
            failure("provider_failure", "Preview tracking is unavailable")
        })
    }

    pub fn provider_lease(&self) -> &str {
        &self.provider_lease
    }

    pub fn close(&self) -> Result<(), crate::captured::Unavailable> {
        let mut state = self.lock_state()?;
        if state.leases.values().any(|value| value.pins > 0) {
            return Err(failure(
                "provider_failure",
                "Preview workers are still using resources",
            ));
        }
        state.copies.clear();
        state.sizes.clear();
        state.references.clear();
        state.leases.clear();
        state.total = 0;
        state.directory.take();
        Ok(())
    }
}

pub struct Pin<'a, I, V>
where
    I: Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync,
    V: Fn(&Path, &str) -> Result<(), String> + Send + Sync,
{
    owner: &'a Snapshots<I, V>,
    lease: String,
}

impl<I, V> Drop for Pin<'_, I, V>
where
    I: Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync,
    V: Fn(&Path, &str) -> Result<(), String> + Send + Sync,
{
    fn drop(&mut self) {
        // Never process untrusted bookkeeping or panic while unwinding a worker.
        let Ok(mut state) = self.owner.lock_state() else { return };
        if let Some(entry) = state.leases.get_mut(&self.lease) {
            entry.pins -= 1;
            if entry.pins == 0 && entry.retired {
                Snapshots::<I, V>::remove_lease(&mut state, &self.lease);
            }
        }
        self.owner.changed.notify_all();
    }
}

#[cfg(test)]
mod tests;
