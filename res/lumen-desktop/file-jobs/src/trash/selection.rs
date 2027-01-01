use super::{
    Budget, CONFIRM_SECONDS, Duration, File, HashSet, Identity, Inner, Instant, JobResult,
    MAX_ITEMS, OsStr, PREPARE_SECONDS, Path, Plan, Trash, Value, bounded_names, capture, json,
    limits, selected_identity, token,
};
struct Preparation {
    files: File,
    info: File,
    roots: [Identity; 3],
    budget: Budget,
    now: Instant,
}

impl Trash {
    fn selected_items(
        &self,
        references: Option<&Value>,
    ) -> JobResult<Vec<(String, Option<(u64, u64)>)>> {
        let mut result = Vec::new();
        let mut unique = HashSet::new();
        for row in references
            .and_then(Value::as_array)
            .ok_or("Captured Trash identities are required")?
        {
            let fields = row
                .as_object()
                .filter(|fields| {
                    fields.len() == 2
                        && fields.contains_key("path")
                        && fields.contains_key("identity")
                })
                .ok_or("Captured Trash identities are required")?;
            let path = fields["path"]
                .as_str()
                .map(Path::new)
                .ok_or("Captured Trash identities are required")?;
            if !path.is_absolute() || path.parent() != Some(self.root.join("files").as_path()) {
                return Err("Permanent deletion is limited to personal Trash items".into());
            }
            let item = path
                .file_name()
                .and_then(OsStr::to_str)
                .ok_or("Invalid Trash entry")?
                .to_owned();
            if !unique.insert(item.clone()) {
                return Err("Repeated Trash item".into());
            }
            result.push((item, Some(selected_identity(&fields["identity"])?)));
        }
        Ok(result)
    }
    pub fn prepare(&self, mode: &Value, references: Option<&Value>) -> JobResult<Value> {
        let mode = mode
            .as_str()
            .filter(|value| ["empty", "selected"].contains(value))
            .ok_or("Unsupported Trash confirmation action")?;
        if mode == "selected"
            && references
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty)
        {
            return Err("Select at least one Trash item".into());
        }
        let mut inner = self.state()?;
        if inner.active.is_some() {
            return Err("Wait for the current deletion or stop it first".into());
        }
        let now = Instant::now();
        inner.pending.retain(|_, plan| plan.expires > now);
        if inner.pending.len() >= 32 {
            return Err("Too many pending Trash confirmations".into());
        }
        let budget = Budget {
            nodes: 0,
            bytes: 0,
            manifest_bytes: 0,
            deadline: now + Duration::from_secs(PREPARE_SECONDS),
        };
        let (_, files, info, roots) = self.roots(&mut inner, None)?;
        let selected: Vec<(String, Option<(u64, u64)>)> = if mode == "empty" {
            if references.is_some() {
                return Err("Empty Trash does not accept caller paths".into());
            }
            bounded_names(&files, MAX_ITEMS, budget.deadline)?
                .into_iter()
                .map(|name| (name, None))
                .collect()
        } else {
            self.selected_items(references)?
        };
        if selected.is_empty() {
            return Err("Trash is already empty".into());
        }
        if selected.len() > MAX_ITEMS {
            return Err("Trash selection exceeds the item limit; nothing was changed".into());
        }
        let preparation = Preparation {
            files,
            info,
            roots,
            budget,
            now,
        };
        self.prepare_plan(&mut inner, mode, selected, preparation)
    }

    fn prepare_plan(
        &self,
        inner: &mut Inner,
        mode: &str,
        selected: Vec<(String, Option<(u64, u64)>)>,
        preparation: Preparation,
    ) -> JobResult<Value> {
        let Preparation {
            files,
            info,
            roots,
            mut budget,
            now,
        } = preparation;
        let items = selected
            .into_iter()
            .map(|(name, expected)| {
                capture(
                    (&files, &info),
                    &name,
                    roots[0].mount,
                    &mut budget,
                    expected,
                )
            })
            .collect::<JobResult<Vec<_>>>()?;
        let outcomes = items
            .iter()
            .map(|item| {
                json!({"name":item.label,"storedName":item.name,
            "state":"pending","removedNodes":0,"recoveryPath":"",
            "payloadPath":self.root.join("files").join(&item.name),
            "metadataPath":self.root.join("info").join(&item.metadata)})
            })
            .collect::<Vec<_>>();
        let token = token()?;
        let plan = Plan {
            items,
            outcomes,
            roots,
            expires: now + Duration::from_secs(CONFIRM_SECONDS),
            mode: mode.into(),
        };
        self.reserve(&token, &plan, &inner.history)?;
        let result = json!({"token":token,"mode":mode,"count":plan.items.len(),
            "names":plan.items.iter().map(|item| &item.label).collect::<Vec<_>>(),
            "nodes":budget.nodes,"bytes":budget.bytes,
            "consequence":"These items will be permanently deleted. This action cannot be undone.",
            "expiresIn":CONFIRM_SECONDS,"limits":limits()});
        inner.pending.insert(token, plan);
        Ok(result)
    }
}
