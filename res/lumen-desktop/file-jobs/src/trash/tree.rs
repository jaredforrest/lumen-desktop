use super::{
    AsRawFd, AtomicBool, Facts, File, Instant, JobResult, Ordering, OsStr, TreeRow, Value,
    directory, json, remove_at, stat_fd,
};
struct TreeDeletion<'a> {
    manifest: &'a [TreeRow],
    stop: &'a AtomicBool,
    deadline: Instant,
    outcome: &'a mut Value,
}
impl TreeDeletion<'_> {
    fn visit(&mut self, parent: &File, item: &str, path: &mut Vec<String>) -> JobResult<()> {
        if self.stop.load(Ordering::SeqCst) {
            return Err("Deletion stopped; remaining contents were kept".into());
        }
        if Instant::now() > self.deadline {
            return Err("Deletion reached its time limit; remaining contents were kept".into());
        }
        let expected = self
            .manifest
            .iter()
            .find(|row| row.path == *path)
            .ok_or("Missing captured Trash item")?
            .facts;
        if expected.directory() {
            let child = directory(parent.as_raw_fd(), OsStr::new(item), false)?;
            let current = Facts::from_stat(&stat_fd(&child)?);
            if (current.dev, current.ino, current.mode)
                != (expected.dev, expected.ino, expected.mode)
            {
                return Err("A captured folder was replaced".into());
            }
            let mut children = self
                .manifest
                .iter()
                .filter(|row| row.path.len() == path.len() + 1 && row.path.starts_with(path))
                .map(|row| {
                    row.path
                        .last()
                        .cloned()
                        .ok_or("Missing captured child name")
                })
                .collect::<Result<Vec<_>, _>>()?;
            children.sort();
            children.reverse();
            for next in children {
                path.push(next.clone());
                self.visit(&child, &next, path)?;
                path.pop();
            }
            drop(child);
            remove_at(parent, item, expected, true)?;
        } else {
            remove_at(parent, item, expected, false)?;
        }
        self.outcome["removedNodes"] =
            json!(self.outcome["removedNodes"].as_u64().unwrap_or(0) + 1);
        Ok(())
    }
}
pub(super) fn delete_tree(
    parent: &File,
    manifest: &[TreeRow],
    stop: &AtomicBool,
    deadline: Instant,
    outcome: &mut Value,
) -> JobResult<()> {
    TreeDeletion {
        manifest,
        stop,
        deadline,
        outcome,
    }
    .visit(parent, "data", &mut Vec::new())
}
