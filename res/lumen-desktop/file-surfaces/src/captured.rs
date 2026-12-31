//! Per-provider capabilities bound to exact local filesystem objects.
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
mod application;
mod facts;
use application::AppChoice;
pub use facts::Facts;
const MAX_CAPABILITIES: usize = 10_000;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Unavailable {
    pub reason: &'static str,
    pub message: &'static str,
}

impl Unavailable {
    fn new(reason: &'static str, message: &'static str) -> Self {
        Self { reason, message }
    }
}

impl std::fmt::Display for Unavailable {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(self.message)
    }
}

impl std::error::Error for Unavailable {}

#[derive(Clone, Debug)]
pub struct Selection {
    pub path: PathBuf,
    pub facts: Facts,
    pub resource: Option<PathBuf>,
    pub resource_token: Option<String>,
    choices: Option<(String, HashMap<String, AppChoice>)>,
}

pub struct Captured {
    generation: String,
    entries: Mutex<HashMap<String, Selection>>,
}

fn random_token() -> Result<String, Unavailable> {
    let mut bytes = [0_u8; 24];
    getrandom::fill(&mut bytes).map_err(|_| {
        Unavailable::new(
            "provider_failure",
            "The provider could not create a private capability",
        )
    })?;
    Ok(hex::encode(bytes))
}

impl Captured {
    pub fn new() -> Result<Self, Unavailable> {
        Ok(Self {
            generation: random_token()?,
            entries: Mutex::new(HashMap::new()),
        })
    }

    fn lock_entries(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, Selection>>, Unavailable> {
        self.entries.lock().map_err(|_| {
            Unavailable::new("provider_failure", "Captured selections are unavailable")
        })
    }

    pub fn generation(&self) -> &str {
        &self.generation
    }

    pub fn capture(
        &self,
        path: &Path,
        expected: Option<Facts>,
        resource: Option<PathBuf>,
    ) -> Result<String, Unavailable> {
        if !path.is_absolute() || path.as_os_str().as_encoded_bytes().contains(&0) {
            return Err(Unavailable::new(
                "invalid_request",
                "An absolute local file is required",
            ));
        }
        let current = Facts::read(path)?;
        if !current.supports_actions() {
            return Err(Unavailable::new(
                "unsupported",
                "This file type does not support captured actions",
            ));
        }
        if expected.is_some_and(|old| old != current) {
            return Err(Unavailable::new(
                "source_changed",
                "The selected file changed",
            ));
        }
        let mut entries = self.lock_entries()?;
        if entries.len() >= MAX_CAPABILITIES {
            return Err(Unavailable::new(
                "policy_limit",
                "Too many retained action capabilities; refresh this provider",
            ));
        }
        let key = random_token()?;
        entries.insert(
            key.clone(),
            Selection {
                path: path.to_owned(),
                facts: current,
                resource,
                resource_token: None,
                choices: None,
            },
        );
        Ok(key)
    }

    pub fn selected(&self, key: &str) -> Result<Selection, Unavailable> {
        let selection = self.lock_entries()?
            .get(key)
            .cloned()
            .ok_or_else(|| {
                Unavailable::new(
                    "source_changed",
                    "This captured selection is no longer available",
                )
            })?;
        if Facts::read(&selection.path)? != selection.facts {
            return Err(Unavailable::new(
                "source_changed",
                "The selected file changed",
            ));
        }
        Ok(selection)
    }

    pub fn bind_resource(
        &self,
        key: &str,
        resource: PathBuf,
        token: Option<String>,
    ) -> Result<(), Unavailable> {
        self.selected(key)?;
        let mut entries = self.lock_entries()?;
        let selection = entries.get_mut(key).ok_or_else(|| {
            Unavailable::new(
                "source_changed",
                "This captured selection is no longer available",
            )
        })?;
        selection.resource = Some(resource);
        selection.resource_token = token;
        Ok(())
    }

    pub fn retire(&self, keys: &[String]) {
        let Ok(mut entries) = self.lock_entries() else { return };
        for key in keys {
            entries.remove(key);
        }
    }
}
mod launch;
#[cfg(test)]
mod tests;
