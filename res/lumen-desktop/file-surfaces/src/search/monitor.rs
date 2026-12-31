use super::{Duration, HashSet, Index, Ordering, PathBuf, RecursiveMode, Value, Watcher, json};
impl Index {
    pub fn status(&self) -> Value {
        let status = self.status.lock().unwrap();
        json!({"event":"index","scanning":self.scanning.load(Ordering::SeqCst),"count":status.count,
            "limited":status.limited,"unreadable":status.unreadable,"roots":self.roots})
    }
    pub fn begin_scan(&self, force: bool) -> bool {
        let recent = self
            .status
            .lock()
            .unwrap()
            .last_scan
            .is_some_and(|time| time.elapsed() < Duration::from_secs(60));
        if !force && recent {
            return false;
        }
        if self
            .scanning
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }
        (self.emit)(self.status());
        true
    }
    pub(super) fn set_watches(&self, next: HashSet<PathBuf>) {
        let Ok(mut watched) = self.watched.lock() else {
            return;
        };
        let Ok(mut watcher) = self.watcher.lock() else {
            return;
        };
        let mut failed = 0;
        for path in watched.difference(&next) {
            let _ = watcher.unwatch(path);
        }
        let mut valid = watched.intersection(&next).cloned().collect::<HashSet<_>>();
        for path in next.difference(&watched) {
            if watcher.watch(path, RecursiveMode::NonRecursive).is_ok() {
                valid.insert(path.clone());
                // Enumeration happened before registration, so reconcile files
                // created in that gap through the ordinary bounded dirty pass.
                let _ = self.changes.send(path.clone());
            } else {
                failed += 1;
            }
        }
        *watched = valid;
        if failed > 0 {
            let mut status = self.status.lock().unwrap();
            status.limited = true;
            status.unreadable += failed;
            drop(status);
            (self.emit)(self.status());
        }
    }
    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::SeqCst)
    }
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}
