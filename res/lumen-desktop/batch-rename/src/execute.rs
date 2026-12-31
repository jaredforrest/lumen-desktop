use super::{
    AsRawFd, Facts, OwnedFd, Plan, Plans, Result, Row, Value, at_stat, directory, fd_stat, io,
    json, rename_noreplace,
};

impl Plans {
    pub(super) fn execute(&mut self, request: &Value) -> Result<Value> {
        if request["confirmed"] != Value::Bool(true) {
            return Err("Confirm the preview before renaming".into());
        }
        self.prune();
        let token = request["token"]
            .as_str()
            .ok_or("This rename preview expired or was already used. Preview again")?;
        let plan = self
            .values
            .remove(token)
            .ok_or("This rename preview expired or was already used. Preview again")?;
        if !plan.executable {
            return Err("Resolve the preview conflicts before renaming".into());
        }
        let fd = verify(&plan)?;
        let mut rows = plan.rows;
        let stopped = apply(&fd, &mut rows);
        let public = rows.iter().map(Row::public).collect::<Vec<_>>();
        if unsafe { libc::fsync(fd.as_raw_fd()) } != 0 {
            return Ok(json!({"ok":false,"rows":public,"error":format!(
                "Names changed but the folder durability acknowledgement failed: {}", io::Error::last_os_error())}));
        }
        Ok(json!({"ok":!stopped,"rows":public}))
    }
}
fn verify(plan: &Plan) -> Result<OwnedFd> {
    let fd = directory(&plan.parent)?;
    let parent = fd_stat(&fd)?;
    if (parent.device, parent.inode) != plan.parent_identity {
        return Err("The selected folder changed. Preview again".into());
    }
    for row in &plan.rows {
        if at_stat(&fd, &row.before)? != row.facts {
            return Err("A selected item changed. Nothing was renamed. Preview again".into());
        }
        if row.status == "ready" && at_stat(&fd, &row.after)?.is_some() {
            return Err("A destination appeared. Nothing was renamed. Preview again".into());
        }
    }
    Ok(fd)
}
fn rename(fd: &OwnedFd, row: &mut Row, previous: Facts) -> Result<Facts> {
    if at_stat(fd, &row.before)? != Some(previous) {
        return Err("The selected item changed before its rename".into());
    }
    rename_noreplace(fd, &row.before, &row.after)?;
    row.status = "renamed";
    at_stat(fd, &row.after)?.ok_or("The renamed item changed concurrently".into())
}
fn apply(fd: &OwnedFd, rows: &mut [Row]) -> bool {
    let mut stopped = false;
    for index in 0..rows.len() {
        if rows[index].status == "conflict" {
            rows[index].status = "skipped";
            continue;
        }
        if rows[index].status == "unchanged" {
            continue;
        }
        if stopped {
            rows[index].status = "not_run";
            rows[index].error = "Stopped after the preceding error".into();
            continue;
        }
        let Some(previous) = rows[index].facts else {
            rows[index].status = "failed";
            rows[index].error = "Missing captured identity; preview the selection again".into();
            stopped = true;
            continue;
        };
        let result = rename(fd, &mut rows[index], previous);
        match result {
            Ok(observed) => {
                if !previous.stable_after_rename(observed) {
                    stopped = true;
                    rows[index].error =
                        "The renamed item changed concurrently; remaining changes stopped".into();
                } else {
                    refresh_hardlinks(rows, previous, observed);
                }
            }
            Err(error) => {
                if rows[index].status != "renamed" {
                    rows[index].status = "failed";
                }
                rows[index].error = error;
                stopped = true;
            }
        }
    }
    stopped
}
fn refresh_hardlinks(rows: &mut [Row], previous: Facts, observed: Facts) {
    for pending in rows {
        if pending.status == "ready" && pending.facts == Some(previous) {
            pending.facts = Some(observed);
        }
    }
}
