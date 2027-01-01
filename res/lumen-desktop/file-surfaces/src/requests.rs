//! Provider-scoped preview request retirement and retained source ownership.
use crate::captured::Unavailable;
use crate::snapshots::{Pin, Snapshots};
use std::collections::{HashMap, HashSet};
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn invalid(message: &'static str) -> Unavailable {
    Unavailable {
        reason: "invalid_request",
        message,
    }
}

struct Job {
    lease: String,
    source: Option<String>,
    retired: bool,
}

struct Source {
    lease: String,
    owners: HashSet<u64>,
}

struct State {
    jobs: HashMap<u64, Job>,
    sources: HashMap<String, Source>,
    reserved: HashSet<String>,
    last_id: u64,
}

pub struct PreviewRequests<I, V>
where
    I: Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync,
    V: Fn(&Path, &str) -> Result<(), String> + Send + Sync,
{
    resources: Arc<Snapshots<I, V>>,
    generation: String,
    state: Mutex<State>,
}

impl<I, V> PreviewRequests<I, V>
where
    I: Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync,
    V: Fn(&Path, &str) -> Result<(), String> + Send + Sync,
{
    pub fn new(resources: Arc<Snapshots<I, V>>) -> Result<Self, Unavailable> {
        let mut bytes = [0_u8; 24];
        getrandom::fill(&mut bytes)
            .map_err(|_| invalid("Private preview provider identity is unavailable"))?;
        Ok(Self {
            resources,
            generation: hex::encode(bytes),
            state: Mutex::new(State {
                jobs: HashMap::new(),
                sources: HashMap::new(),
                reserved: HashSet::new(),
                last_id: 0,
            }),
        })
    }

    fn lock_state(&self) -> Result<std::sync::MutexGuard<'_, State>, Unavailable> {
        self.state.lock().map_err(|_| Unavailable {
            reason: "provider_failure",
            message: "Preview request tracking is unavailable",
        })
    }

    pub fn generation(&self) -> &str {
        &self.generation
    }

    fn drop_source(state: &mut State, resources: &Snapshots<I, V>, key: &str) {
        if state
            .sources
            .get(key)
            .is_some_and(|source| source.owners.is_empty())
            && !state.reserved.contains(key)
        {
            if let Some(source) = state.sources.remove(key) {
                resources.release(&source.lease);
            }
        }
    }

    pub fn register(&self, request_id: u64, token: Option<&str>) -> Result<(), Unavailable> {
        let mut state = self.lock_state()?;
        if request_id <= state.last_id {
            return Err(invalid("Invalid preview request identity"));
        }
        if state.jobs.len() >= 64 {
            return Err(invalid("Too many outstanding preview requests"));
        }
        state.last_id = request_id;
        let previous: Vec<String> = state.reserved.drain().collect();
        for old in previous {
            if Some(old.as_str()) != token {
                Self::drop_source(&mut state, &self.resources, &old);
            }
        }
        let lease = self.resources.begin()?;
        let source = token.and_then(|key| {
            let source = state.sources.get_mut(key)?;
            source.owners.insert(request_id);
            Some(key.to_owned())
        });
        state.jobs.insert(
            request_id,
            Job {
                lease,
                source,
                retired: false,
            },
        );
        Ok(())
    }

    pub fn work(&self, request_id: u64) -> Result<(String, Pin<'_, I, V>), Unavailable> {
        let lease = {
            let state = self.lock_state()?;
            let job = state
                .jobs
                .get(&request_id)
                .filter(|job| !job.retired)
                .ok_or_else(|| invalid("The preview request was retired"))?;
            job.lease.clone()
        };
        let pin = self.resources.pin(&lease)?;
        Ok((lease, pin))
    }

    pub fn retain_source(&self, request_id: u64, key: &str) -> Result<(), Unavailable> {
        let mut state = self.lock_state()?;
        let State { jobs, sources, .. } = &mut *state;
        let job = jobs
            .get_mut(&request_id)
            .filter(|job| !job.retired)
            .ok_or_else(|| invalid("The preview request was retired"))?;
        if job.source.as_ref().is_some_and(|old| old != key) {
            return Err(invalid("Preview source identity changed"));
        }
        use std::collections::hash_map::Entry;
        let source = match sources.entry(key.to_owned()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let lease = self.resources.begin()?;
                if let Err(error) = self.resources.retain(&lease, key) {
                    self.resources.release(&lease);
                    return Err(error);
                }
                entry.insert(Source { lease, owners: HashSet::new() })
            }
        };
        source.owners.insert(request_id);
        job.source = Some(key.to_owned());
        Ok(())
    }

    pub fn finish(&self, request_id: u64, published: &[PathBuf]) -> Result<(), Unavailable> {
        let state = self.lock_state()?;
        let job = state
            .jobs
            .get(&request_id)
            .filter(|job| !job.retired)
            .ok_or_else(|| invalid("The preview request was retired"))?;
        self.resources.keep(&job.lease, published)
    }
}
mod retirement;
#[cfg(test)]
mod tests;
