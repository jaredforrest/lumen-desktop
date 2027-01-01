use super::{
    AsRawFd, Budget, Captured, Facts, File, Instant, JobResult, MAX_BYTES, MAX_DEPTH,
    MAX_MANIFEST_BYTES, MAX_NODES, OsStr, Path, Read, TreeRow, bounded_names, directory, mount_id,
    observed, open_at, stat_fd, unquote_path,
};
fn check_limits(budget: &mut Budget, facts: Facts, prefix: &[String]) -> JobResult<()> {
    budget.nodes += 1;
    if facts.regular() {
        budget.bytes = budget.bytes.saturating_add(facts.size.max(0) as u64);
    }
    budget.manifest_bytes = budget
        .manifest_bytes
        .saturating_add(prefix.iter().map(String::len).sum::<usize>() + 128);
    if budget.nodes > MAX_NODES
        || budget.bytes > MAX_BYTES
        || prefix.len() > MAX_DEPTH
        || budget.manifest_bytes > MAX_MANIFEST_BYTES
    {
        return Err("Trash selection exceeds the declared limits; nothing was changed".into());
    }
    Ok(())
}
fn checked_entry(parent: &File, item: &str, mount: u64) -> JobResult<Facts> {
    let (facts, current_mount) = observed(parent, OsStr::new(item))?;
    if current_mount != mount {
        return Err("Mounted contents cannot be permanently deleted through Trash".into());
    }
    if !(facts.directory() || facts.regular() || facts.symlink()) {
        return Err("Special files cannot be permanently deleted through this action".into());
    }
    Ok(facts)
}
fn capture_tree(
    parent: &File,
    item: &str,
    mount: u64,
    budget: &mut Budget,
    (prefix, result): (&mut Vec<String>, &mut Vec<TreeRow>),
) -> JobResult<()> {
    if Instant::now() > budget.deadline {
        return Err("Trash preparation exceeded its time limit; nothing was changed".into());
    }
    let facts = checked_entry(parent, item, mount)?;
    check_limits(budget, facts, prefix)?;
    result.push(TreeRow {
        path: prefix.clone(),
        facts,
    });
    if facts.directory() {
        let child = directory(parent.as_raw_fd(), OsStr::new(item), false)?;
        if Facts::from_stat(&stat_fd(&child)?) != facts {
            return Err("A selected Trash folder changed".into());
        }
        for name in bounded_names(
            &child,
            MAX_NODES.saturating_sub(budget.nodes),
            budget.deadline,
        )? {
            prefix.push(name.clone());
            capture_tree(&child, &name, mount, budget, (prefix, result))?;
            prefix.pop();
        }
        if Facts::from_stat(&stat_fd(&child)?) != facts {
            return Err("A selected Trash folder changed while it was inspected".into());
        }
    }
    Ok(())
}

fn read_metadata(
    info: &File,
    metadata: &str,
    mount: u64,
    budget: &mut Budget,
) -> JobResult<(Vec<u8>, libc::stat)> {
    let mut descriptor = open_at(
        info.as_raw_fd(),
        OsStr::new(&metadata),
        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK,
        0,
    )?;
    let meta = stat_fd(&descriptor)?;
    if meta.st_mode & libc::S_IFMT != libc::S_IFREG
        // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
        || meta.st_uid != unsafe { libc::getuid() }
        || meta.st_size > 65536
        || mount_id(descriptor.as_raw_fd())? != mount
    {
        return Err("Unsupported Trash recovery record".into());
    }
    let mut raw = Vec::new();
    Read::by_ref(&mut descriptor)
        .take(65537)
        .read_to_end(&mut raw)
        .map_err(|error| error.to_string())?;
    budget.manifest_bytes = budget.manifest_bytes.saturating_add(raw.len());
    if budget.manifest_bytes > MAX_MANIFEST_BYTES {
        return Err("Trash recovery records exceed the manifest limit".into());
    }
    if raw.len() > 65536 || Facts::from_stat(&stat_fd(&descriptor)?) != Facts::from_stat(&meta) {
        return Err("Trash recovery record changed".into());
    }
    Ok((raw, meta))
}
fn label(raw: &[u8], item: &str) -> JobResult<String> {
    let text = std::str::from_utf8(&raw).map_err(|error| error.to_string())?;
    let mut section = false;
    let mut original = None;
    for line in text.lines() {
        if line.starts_with('[') {
            section = line.trim() == "[Trash Info]";
            continue;
        }
        if section {
            if let Some(value) = line.strip_prefix("Path=") {
                original = Some(unquote_path(value)?);
            }
        }
    }
    let original = original.ok_or("Missing Trash recovery path")?;
    if original.contains('\0') {
        return Err("Invalid Trash recovery path".into());
    }
    let label = Path::new(&original)
        .file_name()
        .and_then(OsStr::to_str)
        .filter(|value| !value.is_empty())
        .unwrap_or(item)
        .to_owned();
    Ok(label)
}
pub(super) fn capture(
    (files, info): (&File, &File),
    item: &str,
    mount: u64,
    budget: &mut Budget,
    expected: Option<(u64, u64)>,
) -> JobResult<Captured> {
    if item.is_empty() || item == "." || item == ".." || item.contains('/') || item.contains('\0') {
        return Err("Invalid Trash entry".into());
    }
    let metadata = format!("{item}.trashinfo");
    let (raw, meta) = read_metadata(info, &metadata, mount, budget)?;
    let label = label(&raw, item)?;
    let mut tree = Vec::new();
    capture_tree(files, item, mount, budget, (&mut Vec::new(), &mut tree))?;
    if expected.is_some_and(|(dev, ino)| tree[0].facts.dev != dev || tree[0].facts.ino != ino) {
        return Err("The selected Trash item changed".into());
    }
    Ok(Captured {
        name: item.into(),
        label,
        metadata,
        metadata_facts: Facts::from_stat(&meta),
        tree,
    })
}
