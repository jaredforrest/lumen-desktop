//! Validated Focus profiles and local civil-time schedules.
use crate::Result;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn wall_time() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |duration| duration.as_secs_f64())
}
fn boot_time() -> f64 {
    let mut stamp = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: The initialized timespec stays writable for the whole clock query.
    unsafe {
        libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut stamp);
    }
    stamp.tv_sec as f64 + stamp.tv_nsec as f64 / 1e9
}
mod profiles;
mod storage;
use profiles::{default_profiles, profile};
fn local_day_minute() -> (u64, u64) {
    let mut now: libc::time_t = 0;
    // SAFETY: Linux tm contains integer fields and a nullable zone pointer, all valid at zero.
    let mut local: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: The input timestamp and destination tm are distinct live locals for localtime_r.
    unsafe {
        libc::time(&mut now);
        libc::localtime_r(&now, &mut local);
    }
    (
        ((local.tm_wday + 6) % 7) as u64,
        (local.tm_hour * 60 + local.tm_min) as u64,
    )
}
fn scheduled(item: &Value, day: u64, minute: u64) -> bool {
    item["schedules"]
        .as_array()
        .is_some_and(|rules| rules.iter().any(|rule| matches_rule(rule, day, minute)))
}
fn matches_rule(rule: &Value, day: u64, minute: u64) -> bool {
    let start = rule["start"].as_u64().unwrap_or(0);
    let end = rule["end"].as_u64().unwrap_or(0);
    let days = rule["days"].as_array();
    let on =
        |day: u64| days.is_some_and(|days| days.iter().any(|value| value.as_u64() == Some(day)));
    if start < end {
        on(day) && start <= minute && minute < end
    } else {
        (on(day) && minute >= start) || (on((day + 6) % 7) && minute < end)
    }
}
pub struct Focus {
    pub path: PathBuf,
    pub profiles: Vec<Value>,
    pub manual: Option<String>,
    pub until: f64,
    pub boot_deadline: f64,
}
impl Focus {
    fn selected(&self) -> Option<&Value> {
        if self.until > 0.0 && (wall_time() >= self.until || boot_time() >= self.boot_deadline) {
            return None;
        }
        if let Some(manual) = &self.manual {
            return self.profiles.iter().find(|item| item["id"] == *manual);
        }
        let (day, minute) = local_day_minute();
        self.profiles
            .iter()
            .find(|item| scheduled(item, day, minute))
    }
    pub fn state(&self) -> Value {
        let active = self.selected();
        json!({"profiles":self.profiles,"active":active.and_then(|item| item["id"].as_str()).unwrap_or(""),
            "name":active.and_then(|item| item["name"].as_str()).unwrap_or(""),
            "until":self.until,"scheduled":self.manual.is_none()})
    }
    pub fn active(&self) -> bool {
        self.selected().is_some()
    }
    pub fn allows(&self, app: &str, urgency: u8) -> bool {
        self.selected().is_none_or(|item| {
            item["allowedApps"]
                .as_array()
                .is_some_and(|apps| apps.iter().any(|value| value == app))
                || urgency == 2 && item["allowCritical"] == true
        })
    }
    pub fn expire(&mut self) -> Result<bool> {
        if self.until > 0.0 && (wall_time() >= self.until || boot_time() >= self.boot_deadline) {
            self.manual = None;
            self.until = 0.0;
            self.boot_deadline = 0.0;
            self.save()?;
            return Ok(true);
        }
        Ok(false)
    }
    pub fn command(&mut self, data: &Value) -> Result<()> {
        match data["operation"].as_str().unwrap_or("activate") {
            "profile" => {
                let item = profile(&data["profile"])?;
                if let Some(index) = self.profiles.iter().position(|row| row["id"] == item["id"]) {
                    self.profiles[index] = item;
                } else if self.profiles.len() < 20 {
                    self.profiles.push(item);
                } else {
                    return Err("Too many Focus profiles".into());
                }
            }
            "activate" => {
                let manual = match data.get("profile") {
                    None => Some(String::new()),
                    Some(Value::Null) => None,
                    Some(Value::String(value))
                        if value.is_empty()
                            || self.profiles.iter().any(|item| item["id"] == *value) =>
                    {
                        Some(value.clone())
                    }
                    _ => return Err("Unknown Focus".into()),
                };
                let seconds = data
                    .get("seconds")
                    .map_or(Some(0), Value::as_u64)
                    .filter(|value| *value <= 86400)
                    .ok_or("Invalid Focus duration")?;
                self.manual = manual;
                self.until = if seconds > 0 {
                    wall_time() + seconds as f64
                } else {
                    0.0
                };
                self.boot_deadline = if seconds > 0 {
                    boot_time() + seconds as f64
                } else {
                    0.0
                };
            }
            _ => return Err("Unknown Focus operation".into()),
        }
        self.save()
    }
}

#[cfg(test)]
mod tests;
