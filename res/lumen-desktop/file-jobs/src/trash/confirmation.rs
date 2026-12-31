use super::{
    Arc, Instant, JobResult, MAX_ERROR_BYTES, MAX_JOURNAL_BYTES, MAX_NODES, Ordering, Plan, Trash,
    Value, bounded_public, encoded_size, json, limits, thread, token_value,
};
impl Trash {
    pub(super) fn status_payload(
        history: &[Value],
        busy: bool,
        operations: Option<Vec<Value>>,
    ) -> Value {
        let selected = operations.unwrap_or_else(|| history.last().into_iter().cloned().collect());
        json!({"available":true,"busy":busy,"operations":selected,
            "history":history.iter().rev().take(40).collect::<Vec<_>>().into_iter().rev().map(|entry|
                json!({"id":entry["id"],"state":entry["state"],"count":entry["items"].as_array().map_or(0,Vec::len),
                    "message":entry["message"].as_str().unwrap_or("")})).collect::<Vec<_>>(),
            "limits":limits(),"scope":"Recognized items already in personal Trash only"})
    }

    fn reserve_items(&self, token: &str, plan: &Plan) -> Vec<Value> {
        let mut items = Vec::new();
        for (index, outcome) in plan.outcomes.iter().enumerate() {
            let stage = self
                .root
                .join(".lumen-deletion")
                .join(format!("{token}-{index}"));
            let mut item = outcome.clone();
            item["state"] = json!("interrupted");
            item["removedNodes"] = json!(MAX_NODES);
            item["recoveryPath"] = json!(stage);
            item["uncertain"] = json!(true);
            item["error"] = json!("\\".repeat(MAX_ERROR_BYTES / 2 - 1));
            item["errorTruncated"] = json!(false);
            for (key, part) in [
                ("payloadPath", "data"),
                ("metadataPath", "record.trashinfo"),
            ] {
                let alternate = json!(stage.join(part));
                if encoded_size(&alternate) > encoded_size(&item[key]) {
                    item[key] = alternate;
                }
            }
            items.push(item);
        }
        items
    }
    pub(super) fn reserve(&self, token: &str, plan: &Plan, history: &[Value]) -> JobResult<()> {
        let items = self.reserve_items(token, plan);
        let operation = json!({"id":token,"mode":plan.mode,"state":"interrupted",
            "started":-1.7976931348623157e308_f64,"items":items,"message":"\u{10ffff}".repeat(1024)});
        let mut candidate = history.to_vec();
        candidate.push(operation.clone());
        while candidate.len() > 40 {
            let index = candidate
                .iter()
                .position(|value| value["id"] != token && value["state"] == "complete")
                .ok_or(
                    "Review retained incomplete Trash operations before starting another deletion",
                )?;
            candidate.remove(index);
        }
        for value in &candidate {
            bounded_public(Self::status_payload(
                &candidate,
                false,
                Some(vec![value.clone()]),
            ))?;
        }
        bounded_public(json!({"operation":operation}))?;
        let mut operations = serde_json::Map::new();
        for operation in &candidate {
            operations.insert(
                operation["id"]
                    .as_str()
                    .ok_or("Invalid Trash journal operation")?
                    .into(),
                operation.clone(),
            );
        }
        if encoded_size(&json!({"version":1,"operations":operations})) > MAX_JOURNAL_BYTES {
            return Err(
                "Trash journal cannot reserve all possible outcomes; nothing was changed".into(),
            );
        }
        Ok(())
    }

    pub fn confirm(self: &Arc<Self>, value: &Value, jobs_busy: bool) -> JobResult<Value> {
        let token = token_value(value)?.to_owned();
        let mut slot = self.worker.lock().map_err(|_| "Trash worker interrupted")?;
        let mut inner = self.state()?;
        if let Some(operation) = inner.history.iter().find(|entry| entry["id"] == token) {
            let status = Self::status_payload(
                &inner.history,
                inner.active.is_some(),
                Some(vec![operation.clone()]),
            );
            return bounded_public(status);
        }
        let plan = Self::take_confirmation(&mut inner, &token, jobs_busy)?;
        let (_root, _files, _info, _) = self.roots(&mut inner, Some(plan.roots))?;
        self.reserve(&token, &plan, &inner.history)?;
        let previous = inner.history.clone();
        inner.history.push(
            json!({"id":token,"mode":plan.mode,"state":"running","started":crate::now()?,
            "items":plan.outcomes,"message":"Permanent deletion started"}),
        );
        while inner.history.len() > 40 {
            let index = inner
                .history
                .iter()
                .position(|entry| entry["id"] != token && entry["state"] == "complete")
                .ok_or(
                    "Review retained incomplete Trash operations before starting another deletion",
                )?;
            inner.history.remove(index);
        }
        let status = match bounded_public(Self::status_payload(&inner.history, true, None)) {
            Ok(status) => status,
            Err(error) => {
                inner.history = previous;
                return Err(error);
            }
        };
        if let Err(error) = self.persist(&mut inner) {
            inner.history = previous;
            return Err(error);
        }
        inner.active = Some(token.clone());
        self.stop.store(false, Ordering::SeqCst);
        drop(inner);
        *slot = Some(self.start_worker(slot.take(), token, plan)?);
        Ok(status)
    }
    fn take_confirmation(
        inner: &mut super::Inner,
        token: &str,
        jobs_busy: bool,
    ) -> JobResult<Plan> {
        if inner.active.is_some() {
            return Err("Wait for the current deletion or stop it first".into());
        }
        if jobs_busy {
            return Err("Wait for the current file operation or cancel it first".into());
        }
        let plan = inner
            .pending
            .remove(token)
            .ok_or("This confirmation expired; review the Trash again")?;
        if plan.expires <= Instant::now() {
            return Err("This confirmation expired; review the Trash again".into());
        }
        Ok(plan)
    }
    fn start_worker(
        self: &Arc<Self>,
        previous: Option<thread::JoinHandle<()>>,
        token: String,
        plan: Plan,
    ) -> JobResult<thread::JoinHandle<()>> {
        if let Some(previous) = previous {
            let _ = previous.join();
        }
        let engine = Arc::clone(self);
        let id = token.clone();
        thread::Builder::new()
            .spawn(move || engine.run(&id, plan))
            .map_err(|error| {
                let message = format!("Could not start Trash worker: {error}");
                self.finish_operation(&token, Err(message.clone()));
                message
            })
    }
}
