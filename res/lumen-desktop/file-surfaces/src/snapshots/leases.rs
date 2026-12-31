use super::{
    Duration, HashSet, Lease, Metadata, Path, PathBuf, Pin, Snapshots, State, failure, fs, token,
};
impl<I, V> Snapshots<I, V>
where
    I: Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync,
    V: Fn(&Path, &str) -> Result<(), String> + Send + Sync,
{
    pub fn begin(&self) -> Result<String, crate::captured::Unavailable> {
        let key = token()?;
        self.state.lock().unwrap().leases.insert(
            key.clone(),
            Lease {
                tokens: HashSet::new(),
                pins: 0,
                retired: false,
            },
        );
        Ok(key)
    }

    pub(super) fn live(state: &State, lease: &str) -> Result<(), crate::captured::Unavailable> {
        if state.leases.get(lease).is_some_and(|entry| !entry.retired) {
            Ok(())
        } else {
            Err(failure("source_changed", "The preview request was retired"))
        }
    }

    pub(super) fn attach(state: &mut State, lease: &str, key: &str) {
        state
            .leases
            .get_mut(lease)
            .unwrap()
            .tokens
            .insert(key.to_owned());
        state
            .references
            .entry(key.to_owned())
            .or_default()
            .insert(lease.to_owned());
    }

    pub(super) fn detach(state: &mut State, lease: &str, key: &str) {
        if let Some(entry) = state.leases.get_mut(lease) {
            entry.tokens.remove(key);
        }
        if let Some(references) = state.references.get_mut(key) {
            references.remove(lease);
            if references.is_empty() {
                if let Some(path) = state.copies.remove(key) {
                    let _ = fs::remove_file(path);
                }
                state.total = state
                    .total
                    .saturating_sub(state.sizes.remove(key).unwrap_or(0));
                state.references.remove(key);
            }
        }
    }

    pub(super) fn remove_lease(state: &mut State, lease: &str) {
        if let Some(entry) = state.leases.get(lease) {
            let keys: Vec<String> = entry.tokens.iter().cloned().collect();
            for key in keys {
                Self::detach(state, lease, &key);
            }
        }
        state.leases.remove(lease);
    }

    pub fn pin(&self, lease: &str) -> Result<Pin<'_, I, V>, crate::captured::Unavailable> {
        let mut state = self.state.lock().unwrap();
        Self::live(&state, lease)?;
        state.leases.get_mut(lease).unwrap().pins += 1;
        Ok(Pin {
            owner: self,
            lease: lease.to_owned(),
        })
    }

    pub fn retain(&self, lease: &str, key: &str) -> Result<(), crate::captured::Unavailable> {
        let mut state = self.state.lock().unwrap();
        Self::live(&state, lease)?;
        if !state.copies.contains_key(key) {
            return Err(failure(
                "source_changed",
                "The preview resource was retired",
            ));
        }
        Self::attach(&mut state, lease, key);
        Ok(())
    }

    pub fn keep(&self, lease: &str, paths: &[PathBuf]) -> Result<(), crate::captured::Unavailable> {
        let mut state = self.state.lock().unwrap();
        Self::live(&state, lease)?;
        let keys: Vec<String> = state.leases[lease].tokens.iter().cloned().collect();
        for key in keys {
            if !state
                .copies
                .get(&key)
                .is_some_and(|path| paths.contains(path))
            {
                Self::detach(&mut state, lease, &key);
            }
        }
        Ok(())
    }

    pub fn release(&self, lease: &str) -> bool {
        let mut state = self.state.lock().unwrap();
        let Some(entry) = state.leases.get_mut(lease) else {
            return true;
        };
        entry.retired = true;
        if entry.pins == 0 {
            Self::remove_lease(&mut state, lease);
        }
        self.changed.notify_all();
        !state.leases.contains_key(lease)
    }

    pub fn wait_released(&self, lease: &str, timeout: Duration) -> bool {
        let state = self.state.lock().unwrap();
        self.changed
            .wait_timeout_while(state, timeout, |state| state.leases.contains_key(lease))
            .unwrap()
            .0
            .leases
            .get(lease)
            .is_none()
    }
}
