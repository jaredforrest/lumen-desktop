//! Private D-Bus, settings, compositor lock, and restart process fixture.
use futures_util::StreamExt;
use lumen_notifications::{BUS, PATH, UI};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{BufRead, Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Stdio};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicI64, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zbus::{
    Connection, Proxy,
    zvariant::{OwnedValue, Str},
};

#[path = "process/client.rs"]
mod client;
#[path = "process/delivery.rs"]
mod delivery;
#[path = "process/fixture.rs"]
mod fixture;
#[path = "process/peer.rs"]
mod peer;
#[path = "process/policies.rs"]
mod policies;
use client::{command, notify, snapshot, wait_owner, wait_policy, watch};
use fixture::{Fixture, Service, fake_settings};
use peer::LockPeer;
#[tokio::main]
async fn private() {
    let fixture = Fixture::new();
    let conn = Connection::session().await.unwrap();
    let bus = Proxy::new(
        &conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    .unwrap();
    let mut peer: Option<LockPeer> = None;
    for iteration in 0..2 {
        let mut service = start(&fixture, &bus).await;
        let ui = Proxy::new(&conn, BUS, PATH, UI).await.unwrap();
        let standard = Proxy::new(&conn, BUS, PATH, BUS).await.unwrap();
        let state = snapshot(&ui).await;
        assert_eq!(state["ready"], true);
        assert_eq!(state["lock"], json!({"known":false,"locked":true}));
        assert_eq!(state["previewsVisible"], false);
        assert_eq!(state["instance"].as_str().unwrap().len(), 32);
        assert_eq!(state["focus"]["active"], "");
        let probe: String = ui.call("Probe", &()).await.unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&probe).unwrap()["instance"],
            state["instance"]
        );
        if iteration == 0 {
            watch(&fixture, state["instance"].as_str().unwrap());
            delivery::check(&fixture, &standard, &ui, &mut peer).await;
            policies::check(&standard, &ui).await;
        } else {
            assert!(!state["rows"].as_array().unwrap().is_empty());
            assert!(
                state["rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|row| row["active"] == false
                        && row["actions"] == json!([])
                        && row["unread"] == false)
            );
        }
        if iteration == 0 {
            drop(peer.take());
        }
        let _ = service.0.kill();
        let _ = service.0.wait();
        wait_owner(&bus, false).await;
    }
    drop(peer);
    verify_stopped(&fixture);
}

async fn start(fixture: &Fixture, bus: &Proxy<'_>) -> Service {
    let mut early = Service(
        fixture
            .command()
            .args(["watch", "9"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    thread::sleep(Duration::from_millis(150));
    assert!(
        early.0.try_wait().unwrap().is_none(),
        "watch exited before the notification service started"
    );
    let child = fixture
        .command()
        .arg("serve")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let service = Service(child);
    wait_owner(&bus, true).await;
    let mut line = String::new();
    std::io::BufReader::new(early.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let initial: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(initial["transport"], "9");
    assert_eq!(initial["ready"], true);
    assert_eq!(initial["previewsVisible"], false);
    drop(early);
    service
}
fn main() {
    let program = env::args().next().unwrap();
    if Path::new(&program)
        .file_name()
        .is_some_and(|name| name == "lumen-nix-settings")
    {
        fake_settings();
    }
    if env::args().any(|arg| arg == "--private") {
        private();
        return;
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let bus_root =
        env::temp_dir().join(format!("lumen-notification-bus-{}-{nonce}", process::id()));
    fs::create_dir(&bus_root).unwrap();
    let config = bus_root.join("bus.conf");
    fs::write(&config, format!(
        "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth>\
         <policy context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/>\
         <allow own=\"*\"/></policy></busconfig>",
        bus_root.display()
    )).unwrap();
    let mut session = Command::new("timeout");
    session
        .args(["40", "dbus-run-session"])
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe().unwrap())
        .arg("--private");
    let result = session
        .envs([("HOME", &bus_root), ("XDG_RUNTIME_DIR", &bus_root)])
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .output()
        .unwrap();
    fs::remove_dir_all(&bus_root).unwrap();
    assert!(
        result.status.success(),
        "{} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
fn verify_stopped(fixture: &Fixture) {
    let unavailable = fixture
        .command()
        .args(["watch", "9"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!unavailable.status.success());
    assert!(
        String::from_utf8_lossy(&unavailable.stderr).contains("Notification service did not start")
    );
    assert_eq!(
        fs::metadata(fixture.root.join("state/focus.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}
