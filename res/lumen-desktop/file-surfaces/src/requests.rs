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
        let mut state = self.state.lock().unwrap();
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
        let source = token
            .filter(|key| state.sources.contains_key(*key))
            .map(ToOwned::to_owned);
        let lease = self.resources.begin()?;
        if let Some(key) = &source {
            state
                .sources
                .get_mut(key)
                .unwrap()
                .owners
                .insert(request_id);
        }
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
            let state = self.state.lock().unwrap();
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
        let mut state = self.state.lock().unwrap();
        let job = state
            .jobs
            .get(&request_id)
            .filter(|job| !job.retired)
            .ok_or_else(|| invalid("The preview request was retired"))?;
        if job.source.as_ref().is_some_and(|old| old != key) {
            return Err(invalid("Preview source identity changed"));
        }
        if !state.sources.contains_key(key) {
            let lease = self.resources.begin()?;
            if let Err(error) = self.resources.retain(&lease, key) {
                self.resources.release(&lease);
                return Err(error);
            }
            state.sources.insert(
                key.to_owned(),
                Source {
                    lease,
                    owners: HashSet::new(),
                },
            );
        }
        state
            .sources
            .get_mut(key)
            .unwrap()
            .owners
            .insert(request_id);
        state.jobs.get_mut(&request_id).unwrap().source = Some(key.to_owned());
        Ok(())
    }

    pub fn finish(&self, request_id: u64, published: &[PathBuf]) -> Result<(), Unavailable> {
        let state = self.state.lock().unwrap();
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
