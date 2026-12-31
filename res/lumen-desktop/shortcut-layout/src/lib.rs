pub mod xkb;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use xkb::{Activation, Model};

fn text<'a>(value: &'a Value, key: &str, max: usize) -> Result<&'a str, String> {
    value[key]
        .as_str()
        .filter(|s| s.len() <= max && !s.chars().any(char::is_control))
        .ok_or_else(|| format!("Invalid keyboard {key}"))
}
fn number(value: &Value, max: u64) -> Result<u32, String> {
    value
        .as_u64()
        .filter(|v| *v <= max)
        .map(|v| v as u32)
        .ok_or_else(|| "Invalid keyboard number".into())
}
fn flag(value: &Value, key: &str) -> Result<bool, String> {
    value[key]
        .as_bool()
        .ok_or_else(|| format!("Invalid keyboard {key}"))
}
fn charge(row: &Value, remaining: &mut usize) -> Result<(), String> {
    let size = serde_json::to_vec(row)
        .map_err(|_| "Keyboard output unavailable")?
        .len();
    *remaining = remaining
        .checked_sub(size)
        .ok_or("Keyboard output row budget exceeded")?;
    Ok(())
}
#[derive(Clone)]
struct Binding {
    kind: String,
    keys: Vec<u32>,
    mode: String,
    device: String,
    mods: u8,
    group: Option<u32>,
    release: bool,
    locked: bool,
    inhibited: bool,
    no_repeat: bool,
}
impl Binding {
    fn read_keys(value: &Value, kind: &str) -> Result<Vec<u32>, String> {
        let keys = value["keys"]
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= 8)
            .ok_or("Invalid keyboard keys")?
            .iter()
            .map(|v| number(v, u32::MAX as u64))
            .collect::<Result<Vec<_>, _>>()?;
        if kind == "code" && keys.iter().any(|key| *key > 1023) {
            return Err("Keyboard code exceeds limits".into());
        }
        Ok(keys)
    }
    fn read(value: &Value) -> Result<Self, String> {
        let kind = text(value, "kind", 8)?;
        if !["code", "symbol"].contains(&kind) {
            return Err("Unknown keyboard binding kind".into());
        }
        let keys = Self::read_keys(value, kind)?;
        Ok(Self {
            kind: kind.into(),
            keys,
            mode: text(value, "mode", 128)?.into(),
            device: text(value, "device", 256)?.into(),
            mods: number(&value["modifiers"], 255)? as u8,
            group: if value["group"].is_null() {
                None
            } else {
                Some(number(&value["group"], 7)?)
            },
            release: flag(value, "release")?,
            locked: flag(value, "locked")?,
            inhibited: flag(value, "inhibited")?,
            no_repeat: flag(value, "noRepeat")?,
        })
    }
    fn activation(&self, model: &Model, layout: u32) -> BTreeSet<Activation> {
        if self.keys.len() != 1 || self.group.is_some_and(|v| v != layout) {
            BTreeSet::new()
        } else {
            model.activations(&self.kind, self.keys[0], self.mods)
        }
    }
    fn overlaps(&self, other: &Self) -> bool {
        self.mode == other.mode
            && self.release == other.release
            && (self.device == "*" || other.device == "*" || self.device == other.device)
    }
    fn identity(&self) -> Value {
        json!({"kind":self.kind,"keys":self.keys,"mode":self.mode,"device":self.device,"modifiers":self.mods,
                "group":self.group,"release":self.release,"locked":self.locked,"inhibited":self.inhibited,
                "noRepeat":self.no_repeat})
    }
}
#[derive(Default)]
pub struct Observer {
    cache: BTreeMap<String, Model>,
}

mod analysis;
mod candidate;
mod observation;
pub use candidate::preflight;
#[cfg(test)]
mod tests;
fn modifiers(physical: &Value, missing: &str, unknown: &str) -> Result<u8, String> {
    let mut mods = 0u8;
    for modifier in physical["modifiers"]
        .as_array()
        .filter(|a| a.len() <= 8)
        .ok_or(missing)?
    {
        let bit = match modifier.as_str() {
            Some("Shift") => 0,
            Some("Lock") => 1,
            Some("Control") => 2,
            Some("Mod1") => 3,
            Some("Mod2") => 4,
            Some("Mod3") => 5,
            Some("Mod4") => 6,
            Some("Mod5") => 7,
            _ => return Err(unknown.into()),
        };
        mods |= 1 << bit;
    }
    Ok(mods)
}
