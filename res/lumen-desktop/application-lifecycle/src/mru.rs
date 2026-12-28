//! Application order is preference data, anchored to exact observed instances.
use crate::{Result, valid_app_id};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

const MAX_ENTRIES: usize = 512;
const MAX_WITNESSES: usize = 2048;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    entries: Vec<Value>,
}
pub fn instance(identity: &Value) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(identity).unwrap_or_default())
    )
}
fn associations(records: &[Value]) -> HashMap<String, HashSet<&str>> {
    let mut associations: HashMap<String, HashSet<&str>> = HashMap::new();
    for record in records {
        if !crate::valid_identity(&record["identity"]) {
            continue;
        }
        if let Some(apps) = record["apps"].as_array() {
            associations
                .entry(instance(&record["identity"]))
                .or_default()
                .extend(
                    apps.iter()
                        .filter_map(Value::as_str)
                        .filter(|app| valid_app_id(app)),
                );
        }
    }
    associations
}
impl History {
    pub fn from_saved(value: &Value, records: &[Value]) -> Result<Self> {
        let rows = value
            .as_array()
            .filter(|r| r.len() <= MAX_ENTRIES)
            .ok_or("Invalid application order")?;
        let associations = associations(records);
        let mut apps = HashSet::new();
        let mut witnesses = 0;
        for row in rows {
            let object = row
                .as_object()
                .filter(|o| {
                    o.len() == 2 && o.contains_key("appId") && o.contains_key("instanceIds")
                })
                .ok_or("Invalid application order entry")?;
            let app = object["appId"]
                .as_str()
                .filter(|s| valid_app_id(s) && apps.insert(*s))
                .ok_or("Invalid application order identity")?;
            let ids = object["instanceIds"]
                .as_array()
                .filter(|ids| !ids.is_empty() && ids.len() <= crate::MAX_PROCESSES)
                .ok_or("Invalid application order witnesses")?;
            witnesses += ids.len();
            if witnesses > MAX_WITNESSES {
                return Err("Application order exceeds witness limit".into());
            }
            let mut seen = HashSet::new();
            for id in ids {
                let id = id
                    .as_str()
                    .filter(|id| valid_id(id) && seen.insert(*id))
                    .ok_or("Invalid application order witness")?;
                if !associations.get(id).is_some_and(|apps| apps.contains(app)) {
                    return Err("Application order witness is not an observed association".into());
                }
            }
        }
        Ok(Self {
            entries: rows.clone(),
        })
    }
    pub fn value(&self) -> Value {
        Value::Array(self.entries.clone())
    }
    pub fn promote(&mut self, app: &str, rows: &[Value]) {
        let Some(row) = rows.iter().find(|row| row["appId"] == app) else {
            return;
        };
        let Some(ids) = row["instanceIds"].as_array().filter(|ids| !ids.is_empty()) else {
            return;
        };
        self.entries.retain(|row| row["appId"] != app);
        self.entries
            .insert(0, json!({"appId":app,"instanceIds":ids}));
        self.entries.truncate(MAX_ENTRIES);
        while self
            .entries
            .iter()
            .map(|r| r["instanceIds"].as_array().map_or(0, Vec::len))
            .sum::<usize>()
            > MAX_WITNESSES
        {
            self.entries.pop();
        }
    }
    pub fn prune(&mut self, rows: &[Value]) {
        self.entries.retain_mut(|entry| {
            let Some(live) = rows.iter().find(|row| row["appId"] == entry["appId"]) else {
                return false;
            };
            let Some(ids) = live["instanceIds"].as_array() else {
                return false;
            };
            if let Some(old) = entry["instanceIds"].as_array_mut() {
                old.retain(|id| ids.contains(id));
                return !old.is_empty();
            }
            false
        });
    }
    pub fn order(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter_map(|row| row["appId"].as_str().map(str::to_owned))
            .collect()
    }
}

#[cfg(test)]
mod tests;
fn valid_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
