use super::{
    MAX_BYTES, MAX_VERSIONS, MetadataExt, NEXT, Ordering, Result, Snapshot, Store,
    Value, Zeroizing, atomic, encode, err, fs, private,
};

impl Store {
    fn validate_directory(&self) -> Result<()> {
        let named = fs::symlink_metadata(&self.path).map_err(err)?;
        let owned = self.directory.metadata().map_err(err)?;
        private(&named)?;
        if !named.is_dir() || (named.dev(), named.ino()) != (owned.dev(), owned.ino()) {
            return Err(err("the captured history directory changed"));
        }
        Ok(())
    }

    pub fn capture(
        &mut self,
        document: Value,
        label: &str,
        summary: &str,
        password: Option<&str>,
    ) -> Result<String> {
        let now = std::time::SystemTime::now();
        let nanos = now
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(err)?
            .as_nanos();
        let id = format!(
            "{nanos:x}-{:x}-{:x}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let date = chrono::DateTime::<chrono::Utc>::from(now)
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let mut candidate = self.archive.clone();
        candidate.versions.push(Snapshot {
            id: id.clone(),
            label: label.chars().take(80).collect(),
            date,
            summary: summary.chars().take(160).collect(),
            document,
        });
        while candidate.versions.len() > MAX_VERSIONS {
            candidate.versions.remove(0);
        }
        let key = password
            .filter(|key| !key.is_empty())
            .or_else(|| {
                self.protected
                    .then(|| self.key.as_ref().map(|key| key.as_str()))
                    .flatten()
            })
            .map(|key| Zeroizing::new(key.to_owned()));
        self.validate_directory()?;
        loop {
            let plain = Zeroizing::new(serde_json::to_vec(&candidate).map_err(err)?);
            let bytes = encode(&plain, key.as_ref().map(|key| key.as_str()))?;
            if bytes.len() <= MAX_BYTES {
                atomic::write_captured(&self.output, &bytes)?;
                self.directory.sync_all().map_err(err)?;
                self.output = atomic::capture_output(self.output.path())?;
                self.archive = candidate;
                self.protected = key.is_some();
                self.key = key;
                return Ok(id);
            }
            if candidate.versions.len() <= 1 {
                return Err(err(
                    "one snapshot exceeds the 32 MiB archive limit; no history was replaced",
                ));
            }
            candidate.versions.remove(0);
        }
    }
}
