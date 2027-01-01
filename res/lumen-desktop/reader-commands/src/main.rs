//! Typed Orca commands, pinned to one local owner and native unlock generation.
#[path = "../../runtime-support/lock.rs"]
mod lock;
use lock::LockAuthority;
use serde_json::{Value, json};
use std::env;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::time::Duration;
use tokio::time::{Instant, timeout};
use zbus::Connection;

type Result<T> = std::result::Result<T, String>;
const SERVICE: &str = "org.gnome.Orca.Service";
const INTERFACE: &str = "org.gnome.Orca.Module";
const SERVICE_51: &str = "org.gnome.Orca1.Service";
const BASE_51: &str = "/org/gnome/Orca1/Service/";
const BASE: &str = "/org/gnome/Orca/Service/";

fn monotonic() -> f64 {
    let mut stamp = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: CLOCK_MONOTONIC writes one timespec into initialized stack storage.
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut stamp);
    }
    stamp.tv_sec as f64 + stamp.tv_nsec as f64 / 1e9
}
mod dispatch;
mod owner;
fn command_kind(value: &str) -> Option<(&'static str, &'static str)> {
    match value {
        "where-am-i" => Some(("WhereAmIPresenter", "WhereAmIBasic")),
        "read-all" => Some(("SayAllPresenter", "SayAll")),
        "stop" => Some(("SpeechManager", "InterruptSpeech")),
        _ => None,
    }
}
#[derive(PartialEq, Eq)]
struct Owner {
    service: &'static str,
    name: String,
    uid: u32,
    pid: u32,
    start: u64,
}
struct Reader {
    connection: Connection,
    authority: LockAuthority,
    deadline: Instant,
    dispatched: bool,
}
impl Reader {
    fn remaining(&self) -> Result<Duration> {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            Err("provider_timeout".into())
        } else {
            Ok(remaining)
        }
    }
}
async fn run(args: &[String]) -> (Value, i32) {
    if args.len() != 1 && args.len() != 2 {
        return (
            json!({"accepted":false,"reason":"unsupported_command","dispatched":false}),
            1,
        );
    }
    let (enabled, command) = if args.len() == 2 && args[0] == "--enabled" {
        (true, args[1].as_str())
    } else if args.len() == 1 {
        (false, args[0].as_str())
    } else {
        return (
            json!({"accepted":false,"reason":"unsupported_command","dispatched":false}),
            1,
        );
    };
    if command_kind(command).is_none() {
        return (
            json!({"accepted":false,"reason":"unsupported_command","dispatched":false}),
            1,
        );
    }
    if !enabled {
        return (
            json!({"accepted":false,"reason":"disabled","dispatched":false}),
            1,
        );
    }
    dispatch_enabled(command).await
}
async fn dispatch_enabled(command: &str) -> (Value, i32) {
    let address = env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default();
    if !address.starts_with("unix:") || address.contains(';') {
        return (
            json!({"accepted":false,"reason":"reader_unavailable","dispatched":false}),
            1,
        );
    }
    let Ok(connection) = Connection::session().await else {
        return (
            json!({"accepted":false,"reason":"reader_unavailable","dispatched":false}),
            1,
        );
    };
    let mut client = Reader {
        connection,
        authority: LockAuthority::new(),
        deadline: Instant::now() + Duration::from_millis(2500),
        dispatched: false,
    };
    match client.execute(command).await {
        Ok(value) => (value, 0),
        Err(reason) => {
            let reason = if client.dispatched
                && !matches!(
                    reason.as_str(),
                    "dispatch_state_changed" | "command_rejected"
                ) {
                "dispatch_unknown".to_owned()
            } else {
                reason
            };
            (
                json!({"accepted":false,"reason":reason,"dispatched":client.dispatched}),
                1,
            )
        }
    }
}
#[tokio::main]
async fn main() {
    let (value, code) = run(&env::args().skip(1).collect::<Vec<_>>()).await;
    println!("{value}");
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_allowlist_is_closed() {
        assert_eq!(
            command_kind("where-am-i"),
            Some(("WhereAmIPresenter", "WhereAmIBasic"))
        );
        assert_eq!(
            command_kind("read-all"),
            Some(("SayAllPresenter", "SayAll"))
        );
        assert_eq!(
            command_kind("stop"),
            Some(("SpeechManager", "InterruptSpeech"))
        );
        assert!(command_kind("arbitrary").is_none());
    }
}
