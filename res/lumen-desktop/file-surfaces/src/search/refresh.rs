use super::{
    Connection, Entry, HashSet, Index, MetadataExt, Ordering, PathBuf, Result, fs,
    normalize, now_ns, params,
};
struct Refresh {
    visited: usize,
    limited: bool,
    stack: Vec<PathBuf>,
    watched: HashSet<PathBuf>,
}
impl Index {
    pub fn refresh_dirty(&self, pending: HashSet<PathBuf>) {
        if self
            .scanning
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let watched = match self.watched.lock() {
            Ok(watched) => watched.clone(),
            Err(_) => {
                self.scanning.store(false, Ordering::SeqCst);
                self.report_unreadable(1);
                return;
            }
        };
        let mut refresh = Refresh {
            visited: 0,
            limited: false,
            stack: pending.into_iter().collect(),
            watched,
        };
        let result = self.refresh_pending(&mut refresh);
        let Refresh {
            limited, watched, ..
        } = refresh;
        if let Ok(mut status) = self.status.lock() {
            match result {
                Ok(count) => {
                    status.count = count;
                    status.limited |= limited;
                }
                Err(_) => status.unreadable += 1,
            }
        }
        self.set_watches(watched);
        self.scanning.store(false, Ordering::SeqCst);
        (self.emit)(self.status());
    }
    fn refresh_pending(&self, r: &mut Refresh) -> Result<usize> {
        let db = self.connect()?;
        while let Some(directory) = r.stack.pop() {
            if r.visited >= 10000 || self.closed.load(Ordering::SeqCst) {
                r.limited = !r.stack.is_empty();
                break;
            }
            self.refresh_directory(&db, r, directory)?;
        }
        db.query_row("SELECT count(*) FROM files", [], |row| {
            row.get::<_, usize>(0)
        })
        .map_err(|e| e.to_string())
    }
    fn refresh_directory(
        &self,
        db: &Connection,
        r: &mut Refresh,
        directory: PathBuf,
    ) -> Result<()> {
        let prefix = format!("{}/", directory.display());
        let mut query = db
            .prepare(
                "SELECT path FROM files WHERE substr(path,1,?)=? AND instr(substr(path,?),'/')=0",
            )
            .map_err(|e| e.to_string())?;
        let existing = query
            .query_map(params![prefix.len(), prefix, prefix.len() + 1], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|e| e.to_string())?
            .filter_map(|value| value.ok())
            .collect::<HashSet<_>>();
        let mut seen = HashSet::new();
        if self.allowed(directory.to_string_lossy().as_ref()).is_ok() {
            if let Ok(entries) = fs::read_dir(&directory) {
                self.update_entries(db, r, entries, &existing, &mut seen)?;
            }
            if r.watched.len() < 8192 {
                r.watched.insert(directory.clone());
            }
        }
        for removed in existing.difference(&seen) {
            let nested = format!("{removed}/");
            db.execute(
                "DELETE FROM files WHERE path=? OR substr(path,1,?)=?",
                params![removed, nested.len(), nested],
            )
            .map_err(|e| e.to_string())?;
            r.watched.retain(|path| {
                path.to_string_lossy() != removed.as_str()
                    && !path.to_string_lossy().starts_with(&nested)
            });
        }
        Ok(())
    }
    fn update_entries(
        &self,
        db: &Connection,
        r: &mut Refresh,
        entries: fs::ReadDir,
        existing: &HashSet<String>,
        seen: &mut HashSet<String>,
    ) -> Result<()> {
        for entry in entries {
            let Ok(Some(Entry {
                name,
                kind,
                metadata: meta,
                path,
            })) = Entry::read(entry)
            else {
                continue;
            };
            let path_text = path.to_string_lossy().into_owned();
            seen.insert(path_text.clone());
            let tags = self.tag_text(&path_text)?;
            db.execute(
                "INSERT OR REPLACE INTO files VALUES (?,?,?,?,?,?,?,?,?)",
                params![
                    path_text,
                    name,
                    normalize(&path_text),
                    normalize(&name),
                    i64::from(kind.is_dir()),
                    meta.len().min(i64::MAX as u64) as i64,
                    meta.mtime() as f64 + meta.mtime_nsec() as f64 / 1e9,
                    now_ns(),
                    tags
                ],
            )
            .map_err(|e| e.to_string())?;
            r.visited += 1;
            if kind.is_dir() && !existing.contains(&path_text) {
                r.stack.push(path);
            }
        }
        Ok(())
    }
}
