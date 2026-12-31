use super::{
    AsRawFd, AtomicBool, Facts, File, Instant, JobResult, Ordering, OsStr, TreeRow, Value,
    directory, json, remove_at, stat_fd,
};
fn visit(
    parent: &File,
    item: &str,
    path: &mut Vec<String>,
    manifest: &[TreeRow],
    stop: &AtomicBool,
    deadline: Instant,
    outcome: &mut Value,
) -> JobResult<()> {
    if stop.load(Ordering::SeqCst) {
        return Err("Deletion stopped; remaining contents were kept".into());
    }
    if Instant::now() > deadline {
        return Err("Deletion reached its time limit; remaining contents were kept".into());
    }
    let expected = manifest
        .iter()
        .find(|row| row.path == *path)
        .ok_or("Missing captured Trash item")?
        .facts;
    if expected.directory() {
        let child = directory(parent.as_raw_fd(), OsStr::new(item), false)?;
        let current = Facts::from_stat(&stat_fd(&child)?);
        if (current.dev, current.ino, current.mode) != (expected.dev, expected.ino, expected.mode) {
            return Err("A captured folder was replaced".into());
        }
        let mut children = manifest
            .iter()
            .filter(|row| row.path.len() == path.len() + 1 && row.path.starts_with(path))
            .map(|row| row.path.last().unwrap().clone())
            .collect::<Vec<_>>();
        children.sort();
        children.reverse();
        for next in children {
            path.push(next.clone());
            visit(&child, &next, path, manifest, stop, deadline, outcome)?;
            path.pop();
        }
        drop(child);
        remove_at(parent, item, expected, true)?;
    } else {
        remove_at(parent, item, expected, false)?;
    }
    outcome["removedNodes"] = json!(outcome["removedNodes"].as_u64().unwrap_or(0) + 1);
    Ok(())
}
pub(super) fn delete_tree(
    parent: &File,
    item: &str,
    manifest: &[TreeRow],
    stop: &AtomicBool,
    deadline: Instant,
    outcome: &mut Value,
) -> JobResult<()> {
    visit(
        parent,
        item,
        &mut Vec::new(),
        manifest,
        stop,
        deadline,
        outcome,
    )
}
