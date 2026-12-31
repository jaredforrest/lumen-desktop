use super::{
    BTreeMap, BTreeSet, DOMAIN, Digest, Fact, Inventory, Lifecycle, MAX_BYTES, Result, Sha256,
    Value, View, hex, identity, json, mru,
};
type Facts = BTreeMap<u32, Fact>;
fn processes(
    lifecycle: &Lifecycle,
    pids: BTreeSet<u32>,
    append: &mut impl FnMut(u8, &Value) -> Result<()>,
) -> Result<Facts> {
    let mut facts = BTreeMap::new();
    for pid in pids {
        let actual = crate::source_process_identity(pid).unwrap_or(Value::Null);
        let registered = lifecycle.processes.get(&pid);
        let alive = registered
            .is_some_and(|process| !crate::exited(&process.handle) && process.identity == actual);
        if registered.is_some_and(|process| {
            process.apps.len() > crate::MAX_APP_IDS
                || process.apps.iter().any(|app| !crate::valid_app_id(app))
        }) {
            return Err("Invalid inventory process advertisements".into());
        }
        let apps = registered
            .map(|process| process.apps.iter().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        let canonical = json!([
            pid,
            identity(&actual)?,
            identity(registered.map(|p| &p.identity).unwrap_or(&Value::Null))?,
            apps,
            alive
        ]);
        append(0, &canonical)?;
        facts.insert(pid, Fact { actual, alive });
    }
    Ok(facts)
}
fn windows(
    lifecycle: &Lifecycle,
    views: &[View],
    facts: &Facts,
    append: &mut impl FnMut(u8, &Value) -> Result<()>,
) -> Result<Vec<Value>> {
    let mut ordered = views.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|view| view.node["id"].as_i64().unwrap());
    let mut supported = Vec::new();
    for view in ordered {
        let fact = view.node["pid"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .and_then(|pid| facts.get(&pid));
        let record = lifecycle.native_record(&view.node).filter(|record| {
            fact.is_some_and(|fact| {
                fact.alive
                    && !fact.actual.is_null()
                    && record["instanceId"] == mru::instance(&fact.actual)
            })
        });
        append(1, &json!([view.canonical, record.is_some()]))?;
        if let Some(record) = record {
            supported.push(record);
        }
    }
    Ok(supported)
}
fn verify_source(source: &Value, views: &[View], facts: &Facts) -> Result<()> {
    if source["kind"] == "native" {
        let view = views
            .iter()
            .find(|view| view.node["id"] == source["conId"])
            .ok_or("Inventory source retired")?;
        let fact = view.node["pid"]
            .as_u64()
            .and_then(|pid| u32::try_from(pid).ok())
            .and_then(|pid| facts.get(&pid))
            .ok_or("Inventory source process unavailable")?;
        if fact.actual.is_null()
            || source["instanceId"] != mru::instance(&fact.actual)
            || source["appId"] != view.node["app_id"]
            || source["foreignId"] != view.node["foreign_toplevel_identifier"]
        {
            return Err("Inventory source process changed".into());
        }
    }
    Ok(())
}
impl Inventory {
    pub fn observation(&self, lifecycle: &Lifecycle) -> Result<Value> {
        if !self.state.borrow().valid {
            return Err("Inventory revision exhausted; restart observation".into());
        }
        let views = self.views.as_ref().ok_or("Managed inventory unavailable")?;
        let observer = self
            .observer
            .as_ref()
            .ok_or("Inventory observer unavailable")?;
        let epoch = lifecycle
            .epoch
            .as_ref()
            .filter(|epoch| hex(&json!(epoch), 24))
            .ok_or("Inventory epoch unavailable")?;
        if lifecycle.processes.len() > crate::MAX_PROCESSES {
            return Err("Inventory process limit".into());
        }
        let pids = members(lifecycle, views);
        let mut hasher = Sha256::new();
        hasher.update(DOMAIN);
        hasher.update(observer.as_bytes());
        hasher.update(epoch.as_bytes());
        let mut used = DOMAIN.len() + observer.len() + epoch.len();
        let mut append = |section: u8, value: &Value| -> Result<()> {
            let encoded = serde_json::to_vec(value).map_err(|_| "Inventory encoding failed")?;
            used = used
                .checked_add(encoded.len() + 5)
                .filter(|used| *used <= MAX_BYTES)
                .ok_or("Managed inventory exceeds byte limit")?;
            hasher.update([section]);
            hasher.update((encoded.len() as u32).to_be_bytes());
            hasher.update(&encoded);
            Ok(())
        };
        let facts = processes(lifecycle, pids, &mut append)?;
        let supported = windows(lifecycle, views, &facts, &mut append)?;
        // Source and captures come from this same immutable publication. A
        // process changing between samples makes native observation unavailable.
        let source = &lifecycle.current_source_focus;
        verify_source(source, views, &facts)?;
        let captures = lifecycle
            .window_history
            .captures(lifecycle)
            .into_iter()
            .filter(|capture| {
                let mut row = capture.clone();
                row.as_object_mut().unwrap().remove("epoch");
                row.as_object_mut().unwrap().remove("groupInstances");
                supported.contains(&row)
            })
            .collect::<Vec<_>>();
        drop(append);
        let digest = format!("{:x}", hasher.finalize());
        let revision = self.publish_revision(&digest)?;
        let witness = json!({"version":1,"observer":observer,"epoch":epoch,"digest":digest,"count":views.len(),
                "revision":revision});
        Ok(
            json!({"version":1,"epoch":epoch,"inventoryWitness":witness,"captures":captures,"source":source}),
        )
    }
    fn publish_revision(&self, digest: &String) -> Result<u64> {
        let mut revision = self.state.borrow_mut();
        if revision.last.as_ref().is_some_and(|last| last != digest) {
            revision.advance();
        }
        if !revision.valid {
            return Err("Inventory revision exhausted; restart observation".into());
        }
        revision.last = Some(digest.clone());
        Ok(revision.value)
    }
}
fn members(lifecycle: &Lifecycle, views: &[View]) -> BTreeSet<u32> {
    let mut pids = lifecycle.processes.keys().copied().collect::<BTreeSet<_>>();
    for view in views {
        if let Some(pid) = view.node["pid"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|pid| *pid >= 2)
        {
            pids.insert(pid);
        }
    }
    pids
}
