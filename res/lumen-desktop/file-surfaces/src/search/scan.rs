use super::{
    Connection, Entry, HashSet, Index, IndexRow, Instant, LIMIT, MetadataExt, Ordering, PathBuf,
    Result, fs, normalize, now_ns, params,
};
#[derive(Default)]
struct Progress {
    count: usize,
    unreadable: usize,
    limited: bool,
    watched: HashSet<PathBuf>,
    pending: Vec<PathBuf>,
}
impl Index {
    pub fn scan(&self) {
        let generation = now_ns();
        let mut progress = Progress::default();
        let result = self.walk(generation, &mut progress);
        let Progress {
            count,
            mut unreadable,
            limited,
            watched,
            ..
        } = progress;
        if result.is_err() {
            unreadable += 1;
        }
        if let Ok(mut status) = self.status.lock() {
            status.count = count;
            status.unreadable = unreadable;
            status.limited = limited;
            status.last_scan = Some(Instant::now());
        }
        self.set_watches(watched);
        self.scanning.store(false, Ordering::SeqCst);
        (self.emit)(self.status());
    }
    fn walk(&self, generation: i64, progress: &mut Progress) -> Result<()> {
        progress.pending = self
            .roots
            .iter()
            .rev()
            .filter(|root| root.is_dir())
            .cloned()
            .collect::<Vec<_>>();
        let mut db = self.connect()?;
        let mut batch = Vec::new();
        while let Some(directory) = progress.pending.pop() {
            if self.closed.load(Ordering::SeqCst) {
                return Ok(());
            }
            if progress.watched.len() < 8192 {
                progress.watched.insert(directory.clone());
            }
            let entries = match fs::read_dir(&directory) {
                Ok(entries) => entries,
                Err(_) => {
                    progress.unreadable += 1;
                    continue;
                }
            };
            self.scan_entries(entries, progress, &mut db, &mut batch, generation)?;
            if progress.limited {
                break;
            }
        }
        if self.closed.load(Ordering::SeqCst) {
            return Ok(());
        }
        Self::write_batch(&mut db, &mut batch)?;
        if !progress.limited {
            db.execute(
                "DELETE FROM files WHERE generation != ?",
                params![generation],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    fn scan_entries(
        &self,
        entries: fs::ReadDir,
        progress: &mut Progress,
        db: &mut Connection,
        batch: &mut Vec<IndexRow>,
        generation: i64,
    ) -> Result<()> {
        for entry in entries {
            let Entry {
                name,
                kind,
                metadata,
                path,
            } = match Entry::read(entry) {
                Ok(Some(entry)) => entry,
                Ok(None) => continue,
                Err(_) => {
                    progress.unreadable += 1;
                    continue;
                }
            };
            let path_text = path.to_string_lossy().into_owned();
            let tags = self.tag_text(&path_text)?;
            batch.push((
                path_text.clone(),
                name.clone(),
                normalize(&path_text),
                normalize(&name),
                i64::from(kind.is_dir()),
                metadata.len().min(i64::MAX as u64) as i64,
                metadata.mtime() as f64 + metadata.mtime_nsec() as f64 / 1e9,
                generation,
                tags,
            ));
            progress.count += 1;
            if kind.is_dir() {
                progress.pending.push(path);
            }
            if batch.len() >= 500 {
                Self::write_batch(db, batch)?;
                self.status.lock().map_err(|_| "Search status is unavailable")?.count = progress.count;
                (self.emit)(self.status());
            }
            if progress.count >= LIMIT {
                progress.limited = true;
                break;
            }
        }
        Ok(())
    }
}
