//! Exact native window order and immutable preview captures; no title lookup.
use crate::{Lifecycle, Result, mru, valid_app_id};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
const LIMIT: usize = 1024;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    entries: Vec<Value>,
}
fn foreign(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 256 && !id.chars().any(char::is_control))
}
fn hash(value: &Value) -> Option<&str> {
    value.as_str().filter(|id| {
        id.len() == 64
            && id
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}
pub(crate) fn captured_window(capture: &Value) -> Option<Value> {
    let mut fields = capture.as_object()?.clone();
    fields.remove("epoch");
    fields.remove("groupInstances");
    Some(Value::Object(fields))
}
impl History {
    pub fn from_saved(value: &Value, processes: &[Value]) -> Result<Self> {
        let rows = value
            .as_array()
            .filter(|rows| rows.len() <= LIMIT)
            .ok_or("Invalid native window order")?;
        let mut associations: HashMap<String, HashSet<&str>> = HashMap::new();
        for process in processes {
            if crate::valid_identity(&process["identity"]) {
                if let Some(apps) = process["apps"].as_array() {
                    associations
                        .entry(mru::instance(&process["identity"]))
                        .or_default()
                        .extend(apps.iter().filter_map(Value::as_str));
                }
            }
        }
        let mut ids = HashSet::new();
        let mut foreign_ids = HashSet::new();
        for row in rows {
            let obj = row
                .as_object()
                .filter(|o| {
                    o.len() == 4
                        && ["conId", "foreignId", "appId", "instanceId"]
                            .iter()
                            .all(|key| o.contains_key(*key))
                })
                .ok_or("Invalid native window record")?;
            obj["conId"]
                .as_i64()
                .filter(|id| *id > 0 && ids.insert(*id))
                .ok_or("Invalid native window ID")?;
            foreign(&row["foreignId"])
                .filter(|id| foreign_ids.insert(*id))
                .ok_or("Invalid native surface witness")?;
            let instance = hash(&row["instanceId"]).ok_or("Invalid native surface witness")?;
            let app = row["appId"]
                .as_str()
                .filter(|app| valid_app_id(app))
                .ok_or("Invalid native application")?;
            if !associations
                .get(instance)
                .is_some_and(|apps| apps.contains(app))
            {
                return Err("Unassociated native process witness".into());
            }
        }
        Ok(Self {
            entries: rows.clone(),
        })
    }
    pub fn value(&self) -> Value {
        Value::Array(self.entries.clone())
    }
    pub fn retain_processes(&mut self, processes: &[Value]) {
        let mut valid = HashSet::new();
        for process in processes {
            if let Some(apps) = process["apps"].as_array() {
                let instance = mru::instance(&process["identity"]);
                for app in apps {
                    valid.insert((instance.clone(), app.clone()));
                }
            }
        }
        self.entries.retain(|row| {
            valid.contains(&(
                row["instanceId"].as_str().unwrap_or_default().to_owned(),
                row["appId"].clone(),
            ))
        });
    }
    pub fn reconcile(&mut self, current: &[Value]) {
        self.entries.retain(|old| current.contains(old));
        for row in current {
            if self.entries.len() >= LIMIT {
                break;
            }
            if !self.entries.contains(row) {
                self.entries.push(row.clone());
            }
        }
    }
    pub fn promote(&mut self, row: Value) {
        if self.entries.contains(&row) {
            self.entries.retain(|old| old != &row);
            self.entries.insert(0, row);
        }
    }
    pub fn captures(&self, lifecycle: &Lifecycle) -> Vec<Value> {
        self.entries
            .iter()
            .filter_map(|row| lifecycle.capture_record(row))
            .collect()
    }
}
mod capture;
