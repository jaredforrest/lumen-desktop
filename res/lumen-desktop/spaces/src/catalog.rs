use super::{HashMap, HashSet, Policy, Result, Value, json, new_id};
impl Policy {
    pub fn require_revision(&self, revision: i64) -> Result<()> {
        if self.state["revision"].as_i64() != Some(revision) {
            Err("Desktop list changed; refresh and try again".into())
        } else {
            Ok(())
        }
    }
    pub fn catalog(&self) -> Vec<Value> {
        let live = self
            .current
            .iter()
            .map(|(id, key)| (key.clone(), *id))
            .collect::<HashMap<_, _>>();
        self.order(None).iter().map(|key|{let item=&self.state["desktops"][key];let id=live.get(key).copied();
                let ws=id.and_then(|id|self.workspaces.iter().find(|ws|ws["id"]==id));
            json!({"logicalId":key,"name":item["name"],
                    "label":item["label"].as_str().map(str::to_owned).unwrap_or_else(||format!("Desktop {}",
                        item["name"].as_str().unwrap_or(""))),"output":item["output"],"outputId":item["output_id"],
                    "available":self.outputs.values().any(|name|item["output"]==*name),
                    "persistent":item["persistent"]==true,"id":id,"focused":ws.is_some_and(|ws|ws["focused"]==true),
                    "visible":ws.is_some_and(|ws|ws["visible"]==true)})
        }).collect()
    }
    pub fn desktop(&self, key: &str, connected: bool) -> Result<Value> {
        let item = self
            .catalog()
            .into_iter()
            .find(|item| item["logicalId"] == key)
            .ok_or("This desktop is no longer available")?;
        if connected && item["available"] != true {
            return Err("The desktop display is disconnected".into());
        }
        Ok(item)
    }
    pub fn create(&mut self, output_id: &str, revision: i64) -> Result<Value> {
        self.require_revision(revision)?;
        let connector = self
            .outputs
            .get(output_id)
            .cloned()
            .ok_or("The desktop display is disconnected")?;
        if self.catalog().len() >= 64 {
            return Err("The desktop limit is 64".into());
        }
        let key = new_id();
        let count = self.state["created_counter"].as_i64().unwrap_or(0) + 1;
        self.state["created_counter"] = json!(count);
        let ordinal = self.state["desktops"]
            .as_object()
            .into_iter()
            .flat_map(|items| items.values())
            .filter_map(|item| item["ordinal"].as_i64())
            .max()
            .unwrap_or(-1)
            + 1;
        self.state["desktops"][&key] = json!({"name":format!("lumen:{key}"),"label":format!("Desktop {count}"),
                "persistent":true,"output":connector,"output_id":output_id,"ordinal":ordinal,"recent":0});
        self.save()?;
        self.desktop(&key, true)
    }
    pub fn reorder(&mut self, output_id: &str, order: &[String], revision: i64) -> Result<()> {
        self.require_revision(revision)?;
        let connector = self
            .outputs
            .get(output_id)
            .ok_or("The desktop display is disconnected")?;
        let current = self.order(Some(connector));
        if order.len() != current.len()
            || order.iter().collect::<HashSet<_>>() != current.iter().collect::<HashSet<_>>()
        {
            return Err(
                "Manual order must contain every desktop on this display exactly once".into(),
            );
        }
        if self.state["display_separate"] == false {
            let cohorts = self.state["display_cohorts"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let mut mapped = Vec::new();
            for key in order {
                let cohort = cohorts
                    .iter()
                    .find(|cohort| cohort["members"][output_id] == *key)
                    .ok_or("Display contexts changed; refresh before reordering")?;
                mapped.push(cohort.clone());
            }
            let ids = mapped
                .iter()
                .filter_map(|cohort| cohort["id"].as_str().map(ToOwned::to_owned))
                .collect::<HashSet<_>>();
            mapped.extend(
                cohorts
                    .iter()
                    .filter(|cohort| !cohort["id"].as_str().is_some_and(|id| ids.contains(id)))
                    .cloned(),
            );
            self.state["display_cohorts"] = json!(mapped);
            self.state["auto_reorder"] = json!(false);
            return self.save();
        }
        let mut slots = current
            .iter()
            .map(|key| self.state["desktops"][key]["ordinal"].as_i64().unwrap_or(0))
            .collect::<Vec<_>>();
        slots.sort();
        for (key, slot) in order.iter().zip(slots) {
            self.state["desktops"][key]["ordinal"] = json!(slot);
        }
        self.state["auto_reorder"] = json!(false);
        self.save()
    }
    pub fn remove(&mut self, source: &str, destination: &str, revision: i64) -> Result<()> {
        self.require_revision(revision)?;
        let old = self.state["desktops"][source].clone();
        let target = self.desktop(destination, true)?;
        if old.is_null() {
            return Err("This desktop is no longer available".into());
        }
        if source == destination || old["output_id"] != target["outputId"] {
            return Err("Choose a different surviving desktop on the same display".into());
        }
        if self.current.values().any(|key| key == source) {
            return Err("The desktop still exists in the compositor".into());
        }
        self.state["desktops"]
            .as_object_mut()
            .ok_or("Invalid desktop state")?
            .remove(source);
        self.save()
    }
    pub fn configure(&mut self, auto: bool) -> Result<()> {
        self.state["auto_reorder"] = json!(auto);
        self.save()
    }
}
