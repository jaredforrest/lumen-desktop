use super::{
    AsRawFd, HashMap, HashSet, Instant, File, PathBuf, Plan, Plans, Result, Row, Value, at_stat,
    directory, fd_stat, json, random_token,
};

use super::rules::{identity, normalize_path, transform, validate_name};
struct Selection {
    parent: PathBuf,
    paths: Vec<PathBuf>,
    expected: Vec<(u64, u64)>,
}
fn selection(request: &Value) -> Result<Selection> {
    let items = request["items"]
        .as_array()
        .filter(|items| (2..=5000).contains(&items.len()))
        .ok_or("Select between 2 and 5,000 items to rename")?;
    let mut paths = Vec::with_capacity(items.len());
    let mut expected = Vec::with_capacity(items.len());
    for item in items {
        let object = item
            .as_object()
            .ok_or("A captured local selection is required")?;
        if object.len() != 2 || !object.contains_key("path") || !object.contains_key("identity") {
            return Err("A captured local selection is required".into());
        }
        paths.push(normalize_path(
            item["path"]
                .as_str()
                .ok_or("A captured local selection is required")?,
        )?);
        expected.push(identity(&item["identity"])?);
    }
    let parent = paths
        .first()
        .and_then(|path| path.parent())
        .ok_or("Select items in one folder")?
        .to_path_buf();
    if paths
        .iter()
        .any(|path| path.parent() != Some(parent.as_path()))
        || paths.iter().collect::<HashSet<_>>().len() != paths.len()
    {
        return Err("Select distinct items in one folder".into());
    }

    Ok(Selection {
        parent,
        paths,
        expected,
    })
}
fn build_rows(
    fd: &File,
    paths: Vec<PathBuf>,
    expected: Vec<(u64, u64)>,
    request: &Value,
) -> Result<Vec<Row>> {
    // SAFETY: the borrowed directory descriptor remains open for the scalar name-limit query.
    let maximum = unsafe { libc::fpathconf(fd.as_raw_fd(), libc::_PC_NAME_MAX) };
    let maximum = if maximum < 0 { 255 } else { maximum as usize };
    let mut rows = Vec::with_capacity(paths.len());
    let mut targets = HashMap::<String, usize>::new();
    for (path, identity) in paths.into_iter().zip(expected) {
        let before = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("A captured local selection is required")?
            .to_owned();
        let after = transform(&before, &request["rule"])?;
        let mut row = Row {
            path: path.to_string_lossy().into_owned(),
            before: before.clone(),
            after: after.clone(),
            status: "ready",
            error: String::new(),
            facts: None,
        };
        let check = (|| -> Result<()> {
            validate_name(&after, maximum)?;
            let facts =
                at_stat(fd, &before)?.ok_or("The selected item changed. Select it again")?;
            if (facts.device, facts.inode) != identity {
                return Err("The selected item changed. Select it again".into());
            }
            row.facts = Some(facts);
            if after == before {
                row.status = "unchanged";
            } else if at_stat(fd, &after)?.is_some() {
                row.status = "conflict";
                row.error = "An item with this name already exists".into();
            }
            Ok(())
        })();
        if let Err(error) = check {
            row.status = "invalid";
            row.error = error;
        }
        *targets.entry(after).or_default() += 1;
        rows.push(row);
    }
    for row in &mut rows {
        if targets[&row.after] > 1 && !matches!(row.status, "invalid" | "unchanged") {
            row.status = "conflict";
            row.error = "Several selected items would have the same name".into();
        }
    }
    Ok(rows)
}
impl Plans {
    pub(super) fn preview(&mut self, request: &Value) -> Result<Value> {
        let policy = if request.get("policy").is_none() {
            "stop"
        } else {
            request["policy"]
                .as_str()
                .ok_or("Choose stop or skip for conflicts")?
        };
        if !matches!(policy, "stop" | "skip") {
            return Err("Choose stop or skip for conflicts".into());
        }
        let Selection {
            parent,
            paths,
            expected,
        } = selection(request)?;
        transform("probe", &request["rule"])?;
        let fd = directory(&parent)?;
        let parent_facts = fd_stat(&fd)?;
        let rows = build_rows(&fd, paths, expected, request)?;
        let count = rows.iter().filter(|row| row.status == "ready").count();
        let executable = count > 0
            && !rows.iter().any(|row| row.status == "invalid")
            && (policy == "skip" || !rows.iter().any(|row| row.status == "conflict"));
        self.prune();
        if self.values.len() >= 64 {
            return Err("Too many rename previews are open. Close one and try again".into());
        }
        let token = random_token()?;
        let result = json!({"token":token,"rows":rows.iter().map(Row::public).collect::<Vec<_>>(),
            "executable":executable,"count":count,"policy":policy});
        self.values.insert(
            token,
            Plan {
                created: Instant::now(),
                parent,
                parent_identity: (parent_facts.device, parent_facts.inode),
                rows,
                executable,
            },
        );
        Ok(result)
    }
}
