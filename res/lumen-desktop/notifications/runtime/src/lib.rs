//! Notification history and policy state, independent of the D-Bus transport.
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
pub mod focus;
pub mod lock;
use focus::Focus;

pub type Result<T> = std::result::Result<T, String>;
pub const BUS: &str = "org.freedesktop.Notifications";
pub const PATH: &str = "/org/freedesktop/Notifications";
pub const UI: &str = "org.lumendesktop.Notifications";
const LIMIT: usize = 100;

#[derive(Clone, Debug, Serialize)]
pub struct Action {
    pub id: String,
    pub label: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: u32,
    pub app: String,
    pub desktop: String,
    pub summary: String,
    pub body: String,
    pub icon: String,
    pub image: String,
    pub actions: Vec<Action>,
    pub urgency: u8,
    pub resident: bool,
    pub transient: bool,
    pub timestamp: i64,
    pub active: bool,
    pub sender: String,
    pub unread: bool,
    pub banner: bool,
    pub delivery: String,
    pub deadline: f64,
    pub banner_deadline: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held_by: Option<String>,
}
#[derive(Clone, Debug)]
pub struct History {
    pub rows: Vec<Row>,
    pub dnd: bool,
    pub next_id: u32,
}
#[derive(Clone, Debug, Default)]
pub struct Effects {
    pub closed: Vec<(u32, u32)>,
    pub invoked: Vec<(u32, String)>,
    pub changed: bool,
}
#[derive(Clone, Debug)]
pub struct Notify {
    pub app: String,
    pub replaces_id: u32,
    pub icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<String>,
    pub desktop: String,
    pub image: String,
    pub urgency: u8,
    pub resident: bool,
    pub transient: bool,
    pub expire_timeout: i32,
    pub sender: String,
}
pub struct Core {
    pub directory: PathBuf,
    pub rows: Vec<Row>,
    pub dnd: bool,
    pub next_id: u32,
    pub policies: BTreeMap<String, String>,
    pub focus: Focus,
}

fn timestamp_ns() -> Result<u128> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos())
}
fn timestamp_ms() -> Result<i64> {
    Ok((timestamp_ns()? / 1_000_000) as i64)
}
pub fn monotonic() -> f64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: The monotonic clock writes into a live timespec with a zero fallback.
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time);
    }
    time.tv_sec as f64 + time.tv_nsec as f64 / 1e9
}
mod commands;
mod delivery;
mod history;
mod icons;
mod lifecycle;
mod unicode;
pub use history::{restore_history, restored_row};
use icons::encode_uri;
pub use icons::{local_image, themed_icon};
#[cfg(test)]
mod tests;
fn notification_app(app: &str, desktop: &str) -> String {
    let app = app.trim();
    if app.is_empty() || app.eq_ignore_ascii_case("notify-send") {
        if desktop.trim().is_empty() {
            "System Notifications".into()
        } else {
            desktop.trim().into()
        }
    } else {
        app.into()
    }
}
fn notification_summary(summary: &str) -> String {
    if summary.trim().is_empty() {
        "Notification".into()
    } else {
        summary.into()
    }
}
fn notification_icon(icon: &str) -> String {
    let icon = themed_icon(icon.trim());
    if icon.is_empty() {
        "application".into()
    } else {
        icon
    }
}
mod persistence;
