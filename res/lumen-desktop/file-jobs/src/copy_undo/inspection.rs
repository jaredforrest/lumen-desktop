use super::{
    AsRawFd, Budget, Facts, File, JobResult, MAX_DEPTH, MAX_NODES, OsStr, Row, evidence, json,
    message, trash,
};
use evidence::{file_hash, link_hash, names, ownership};
struct Inspection {
    mount: u64,
    prefix: Vec<String>,
    rows: Vec<Row>,
    budget: Budget,
}
impl Inspection {
    fn inspect(&mut self, parent: &File, name: &str) -> JobResult<()> {
        let Self {
            mount,
            prefix,
            budget,
            ..
        } = self;
        budget.check()?;
        if prefix.len() > MAX_DEPTH {
            return Err("Copy Undo exceeds its 64-level inspection limit".into());
        }
        let (facts, actual_mount) = trash::observed(parent, OsStr::new(name))?;
        let ownership = ownership(parent, name, facts, *mount, actual_mount)?;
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
        self.record_row(facts, ownership, digest)?;
        if facts.directory() {
            self.inspect_folder(parent, name, facts)?;
        }
        if trash::observed(parent, OsStr::new(name))?.0 != facts {
            return Err("The copied item changed during inspection".into());
        }
        Ok(())
    }

    fn record_row(
        &mut self,
        facts: Facts,
        ownership: libc::stat,
        digest: Option<[u8; 32]>,
    ) -> JobResult<()> {
        let Self {
            prefix,
            rows,
            budget,
            ..
        } = self;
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
    fn inspect_folder(&mut self, parent: &File, name: &str, facts: Facts) -> JobResult<()> {
        let child = trash::directory(parent.as_raw_fd(), OsStr::new(name), false)?;
        if Facts::from_stat(&trash::stat_fd(&child)?) != facts {
            return Err("The copied folder changed during inspection".into());
        }
        for name in names(
            &child,
            MAX_NODES.saturating_sub(self.budget.nodes),
            self.budget.deadline,
        )? {
            self.prefix.push(name.clone());
            self.inspect(&child, &name)?;
            self.prefix.pop();
        }
        if Facts::from_stat(&trash::stat_fd(&child)?) != facts {
            return Err("The copied folder changed during inspection".into());
        }
        Ok(())
    }
}
pub(super) fn manifest(parent: &File, name: &str, mount: u64) -> JobResult<Vec<Row>> {
    let mut inspection = Inspection {
        mount,
        prefix: Vec::new(),
        rows: Vec::new(),
        budget: Budget::new(),
    };
    inspection.inspect(parent, name)?;
    Ok(inspection.rows)
}
