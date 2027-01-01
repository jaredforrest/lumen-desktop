use super::{Arc, Mutex, Output, PathBuf, RecursiveMode, emit, json};
use notify::Watcher as _;
pub(super) struct WatchState {
    watcher: Option<notify::RecommendedWatcher>,
    current: Arc<Mutex<Option<PathBuf>>>,
    output: Output,
}

impl WatchState {
    pub(super) fn new(output: Output) -> Self {
        Self {
            watcher: None,
            current: Arc::new(Mutex::new(None)),
            output,
        }
    }

    fn changed(
        current: &Mutex<Option<PathBuf>>,
        output: &Output,
        event: notify::Result<notify::Event>,
    ) {
        if let Ok(event) = event {
            if event.kind.is_access() {
                return;
            }
            let selected = current.lock().ok().and_then(|path| path.clone());
            if let Some(selected) = selected {
                if event
                    .paths
                    .iter()
                    .any(|path| path == &selected || path.parent() == Some(selected.as_path()))
                {
                    emit(&output, &json!({"event":"changed","path":selected}));
                }
            }
        }
    }
    pub(super) fn set(&mut self, path: PathBuf) -> Result<(), String> {
        let unavailable = "Directory changes could not be watched";
        if self.current.lock().map_err(|_| unavailable)?.as_ref() == Some(&path) {
            return Ok(());
        }
        if self.watcher.is_none() {
            let current = self.current.clone();
            let output = self.output.clone();
            let watcher =
                notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                    Self::changed(&current, &output, event);
                })
                .map_err(|_| unavailable)?;
            self.watcher = Some(watcher);
        }
        let watcher = self.watcher.as_mut().ok_or(unavailable)?;
        // Release the callback lock before asking the watcher to stop.
        let old = self.current.lock().map_err(|_| unavailable)?.take();
        if let Some(old) = old {
            let _ = watcher.unwatch(&old);
        }
        watcher
            .watch(&path, RecursiveMode::NonRecursive)
            .map_err(|_| unavailable)?;
        *self.current.lock().map_err(|_| unavailable)? = Some(path);
        Ok(())
    }
}
