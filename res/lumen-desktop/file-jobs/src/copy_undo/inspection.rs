use super::{
    AsRawFd, Budget, Facts, File, JobResult, MAX_DEPTH, MAX_NODES, OsStr,
    Row, evidence, json, message, trash,
};
use evidence::{file_hash, link_hash, names, ownership};
fn inspect(
    parent: &File,
    name: &str,
    mount: u64,
    prefix: &mut Vec<String>,
    rows: &mut Vec<Row>,
    budget: &mut Budget,
) -> JobResult<()> {
    budget.check()?;
    if prefix.len() > MAX_DEPTH {
        return Err("Copy Undo exceeds its 64-level inspection limit".into());
    }
    let (facts, actual_mount) = trash::observed(parent, OsStr::new(name))?;
    let ownership = ownership(parent, name, facts, mount, actual_mount)?;
    budget.nodes += 1;
    if facts.regular() {
        budget.bytes = budget.bytes.saturating_add(facts.size.max(0) as u64);
    }
    budget.check()?;
    let digest: Option<[u8; 32]> = if facts.regular() {
        Some(file_hash(parent, name, facts, budget)?)
    } else if facts.symlink() {
        Some(link_hash(parent, name)?)
    } else {
        None
    };
    record_row(prefix, rows, budget, facts, ownership, digest)?;
    if facts.directory() {
        inspect_folder(parent, name, mount, prefix, rows, budget, facts)?;
    }
    if trash::observed(parent, OsStr::new(name))?.0 != facts {
        return Err("The copied item changed during inspection".into());
    }
    Ok(())
}

fn record_row(
    prefix: &[String],
    rows: &mut Vec<Row>,
    budget: &mut Budget,
    facts: Facts,
    ownership: libc::stat,
    digest: Option<[u8; 32]>,
) -> JobResult<()> {
    let encoded = serde_json::to_vec(&json!([
        prefix,
        facts.dev,
        facts.ino,
        facts.mode,
        ownership.st_uid,
        ownership.st_gid,
        facts.size,
        facts.mtime_ns.to_string(),
        facts.ctime_ns.to_string(),
        digest.map(|bytes| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
    ]))
    .map_err(message)?;
    budget.manifest = budget.manifest.saturating_add(encoded.len() + 1);
    budget.check()?;
    rows.push(Row {
        path: prefix.to_vec(),
        facts,
        uid: ownership.st_uid,
        gid: ownership.st_gid,
        digest,
    });
    Ok(())
}
fn inspect_folder(
    parent: &File,
    name: &str,
    mount: u64,
    prefix: &mut Vec<String>,
    rows: &mut Vec<Row>,
    budget: &mut Budget,
    facts: Facts,
) -> JobResult<()> {
    let child = trash::directory(parent.as_raw_fd(), OsStr::new(name), false)?;
    if Facts::from_stat(&trash::stat_fd(&child)?) != facts {
        return Err("The copied folder changed during inspection".into());
    }
    for name in names(
        &child,
        MAX_NODES.saturating_sub(budget.nodes),
        budget.deadline,
    )? {
        prefix.push(name.clone());
        inspect(&child, &name, mount, prefix, rows, budget)?;
        prefix.pop();
    }
    if Facts::from_stat(&trash::stat_fd(&child)?) != facts {
        return Err("The copied folder changed during inspection".into());
    }
    Ok(())
}
pub(super) fn manifest(parent: &File, name: &str, mount: u64) -> JobResult<Vec<Row>> {
    let mut rows = Vec::new();
    inspect(
        parent,
        name,
        mount,
        &mut Vec::new(),
        &mut rows,
        &mut Budget::new(),
    )?;
    Ok(rows)
}
