//! Bounded preview membership observations, independent of presentation aliases.
use crate::{Lifecycle, Result, mru};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashSet},
    fs::File,
    io::Read,
};

pub const MAX_VIEWS: usize = 1024;
pub const MAX_BYTES: usize = 1024 * 1024;
const MAX_REVISION: u64 = 9_007_199_254_740_991;
const DOMAIN: &[u8] = b"Lumen.ManagedWindowInventory.v1\0";
#[derive(Debug, PartialEq)]
struct View {
    node: Value,
    canonical: Value,
}
mod canonical;
use canonical::{identity, view};
mod publication;
#[cfg(test)]
mod tests;
#[derive(Debug)]
pub struct Inventory {
    observer: Option<String>,
    views: Option<Vec<View>>,
    state: RefCell<Revision>,
}
#[derive(Debug)]
struct Revision {
    value: u64,
    last: Option<String>,
    valid: bool,
}
impl Revision {
    fn advance(&mut self) {
        self.last = None;
        if let Some(next) = self
            .value
            .checked_add(1)
            .filter(|next| *next <= MAX_REVISION)
        {
            self.value = next;
        } else {
            self.valid = false;
        }
    }
}
impl Default for Inventory {
    fn default() -> Self {
        let mut bytes = [0_u8; 32];
        let observer = File::open("/dev/urandom")
            .and_then(|mut file| file.read_exact(&mut bytes))
            .ok()
            .map(|()| bytes.iter().map(|byte| format!("{byte:02x}")).collect());
        Self {
            observer,
            views: None,
            state: RefCell::new(Revision {
                value: 0,
                last: None,
                valid: true,
            }),
        }
    }
}
fn hex(value: &Value, length: usize) -> bool {
    value.as_str().is_some_and(|s| {
        s.len() == length
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
pub fn valid_witness(value: &Value) -> bool {
    value.as_object().is_some_and(|v| {
        v.len() == 6
            && [
                "version", "observer", "epoch", "digest", "count", "revision",
            ]
            .iter()
            .all(|k| v.contains_key(*k))
    }) && value["version"] == 1
        && hex(&value["observer"], 64)
        && hex(&value["epoch"], 24)
        && hex(&value["digest"], 64)
        && value["count"]
            .as_u64()
            .is_some_and(|n| n <= MAX_VIEWS as u64)
        && value["revision"]
            .as_u64()
            .is_some_and(|n| n <= MAX_REVISION)
}
struct Fact {
    actual: Value,
    alive: bool,
}
impl Inventory {
    pub fn observe_scope_event(&self) {
        self.state.borrow_mut().advance();
    }
    pub fn clear(&mut self) {
        self.views = None;
        self.state.borrow_mut().advance();
    }
    pub fn observe_event(&self, event: &Value) {
        if matches!(
            event["change"].as_str(),
            Some("new" | "close" | "app_id" | "lumen_relationships" | "lumen_projection")
        ) {
            self.state.borrow_mut().advance();
        }
    }
    pub fn refresh(&mut self, nodes: &[Value]) {
        let next = (|| -> Result<Vec<View>> {
            if nodes.len() > MAX_VIEWS {
                return Err("Managed inventory exceeds view limit".into());
            }
            let mut ids = HashSet::new();
            let mut foreign = HashSet::new();
            let mut used = 0_usize;
            let mut views = nodes
                .iter()
                .map(|node| {
                    let row = view(node)?;
                    if !ids.insert(row.node["id"].as_i64().unwrap())
                        || !foreign.insert(
                            row.node["foreign_toplevel_identifier"]
                                .as_str()
                                .unwrap()
                                .to_owned(),
                        )
                    {
                        return Err("Duplicate managed inventory identity".into());
                    }
                    used = used
                        .checked_add(
                            serde_json::to_vec(&row.canonical)
                                .map_err(|_| "Inventory encoding failed")?
                                .len()
                                + 4,
                        )
                        .filter(|used| *used <= MAX_BYTES)
                        .ok_or("Managed inventory exceeds byte limit")?;
                    Ok(row)
                })
                .collect::<Result<Vec<_>>>()?;
            views.sort_by_key(|view| view.node["id"].as_i64().unwrap());
            Ok(views)
        })()
        .ok();
        if next.is_none()
            || self
                .views
                .as_ref()
                .zip(next.as_ref())
                .is_some_and(|(old, new)| old != new)
        {
            self.state.borrow_mut().advance();
        }
        self.views = next;
    }
    pub fn require(&self, lifecycle: &Lifecycle, captured: &Value) -> Result<()> {
        if !valid_witness(captured) {
            return Err("Invalid captured inventory witness".into());
        }
        if self.observation(lifecycle)?["inventoryWitness"] != *captured {
            return Err("Managed window inventory changed; reopen the switcher".into());
        }
        Ok(())
    }
}
