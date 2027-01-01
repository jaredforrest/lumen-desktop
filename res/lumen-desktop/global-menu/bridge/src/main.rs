//! Focus-bound AppMenu registrar and Quickshell JSON bridge.
mod actions;
mod focus;
mod refresh;
mod registrar;
mod watch;
use futures_util::StreamExt;
use lumen_menu_bridge::{Layout, actionable, clean, contains_focus, context, focused};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{Mutex, mpsc};
use watch::{watch_bus, watch_sway};
use zbus::{
    Connection, MatchRule, MessageStream, interface,
    message::{Header, Type},
    zvariant::{OwnedObjectPath, OwnedValue},
};

const REG: &str = "com.canonical.AppMenu.Registrar";
const PATH: &str = "/com/canonical/AppMenu/Registrar";
const MENU: &str = "com.canonical.dbusmenu";
type Result<T> = std::result::Result<T, String>;
#[derive(Clone)]
struct Registration {
    owner: String,
    path: OwnedObjectPath,
    epoch: u64,
}
struct State {
    registrations: HashMap<u32, Registration>,
    epoch: u64,
    snapshot: Value,
    held_token: String,
    output_name: String,
    last_emit: String,
    last_refresh: Instant,
    pending_action: u64,
}
impl State {
    fn new() -> Self {
        Self {
            registrations: HashMap::new(),
            epoch: 0,
            snapshot: json!({"token":"","title":"","supported":false,"menu":null,"revision":null,"windowId":0,
                    "outputName":"","contextAppName":null,"contextWindowId":null,"mainWindowId":null,
                    "appName":"Desktop"}),
            held_token: String::new(),
            output_name: String::new(),
            last_emit: String::new(),
            last_refresh: Instant::now() - Duration::from_secs(5),
            pending_action: 0,
        }
    }
}
#[derive(Clone)]
struct Runtime {
    state: Arc<Mutex<State>>,
    refresh: Arc<AtomicBool>,
    events: mpsc::UnboundedSender<Event>,
}
enum Event {
    Refresh,
    Input(Value),
    Stop,
}
#[derive(Clone)]
struct Registrar(Runtime);
#[derive(Clone)]
struct Ui(Runtime);
fn emit(value: &Value) {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    let _ = writeln!(lock, "{value}");
    let _ = lock.flush();
}
impl Runtime {
    fn queue_refresh(&self) {
        if !self.refresh.swap(true, Ordering::SeqCst) {
            let _ = self.events.send(Event::Refresh);
        }
    }
    async fn publish(&self) {
        let mut state = self.state.lock().await;
        let data = state.snapshot.to_string();
        if data != state.last_emit {
            emit(&state.snapshot);
            state.last_emit = data;
        }
    }
}
async fn run() -> Result<()> {
    if env::var("GLOBAL_MENU_ENABLED").as_deref() != Ok("1")
        && env::var("GLOBAL_MENU_PROTOTYPE").as_deref() != Ok("1")
    {
        return Err("Use the isolated prototype runner; live installation is not enabled.".into());
    }
    let (events, mut receiver) = mpsc::unbounded_channel();
    let runtime = Runtime {
        state: Arc::new(Mutex::new(State::new())),
        refresh: Arc::new(AtomicBool::new(false)),
        events,
    };
    let conn = zbus::connection::Builder::session()
        .map_err(|e| e.to_string())?
        .name(REG)
        .map_err(|e| e.to_string())?
        .serve_at(PATH, Registrar(runtime.clone()))
        .map_err(|e| e.to_string())?
        .serve_at(PATH, Ui(runtime.clone()))
        .map_err(|e| e.to_string())?
        .build()
        .await
        .map_err(|e| e.to_string())?;
    tokio::spawn(watch_sway(runtime.clone()));
    tokio::spawn(watch_bus(conn.clone(), runtime.clone()));
    let input = runtime.events.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(tokio::io::stdin()).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            match serde_json::from_str::<Value>(&line) {
                Ok(value) => {
                    let _ = input.send(Event::Input(value));
                }
                Err(error) => eprintln!("{error}"),
            }
        }
        let _ = input.send(Event::Stop);
    });
    runtime.publish().await;
    runtime.queue_refresh();
    let mut poll = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            event=receiver.recv()=>match event {
                Some(Event::Refresh)=>{runtime.refresh.store(false,Ordering::SeqCst);
                    if let Err(error)=runtime.refresh(&conn).await{eprintln!("{error}");}},
                Some(Event::Input(value))=>runtime.input(&conn,value).await,
                Some(Event::Stop)|None=>break,
            },
            _=poll.tick()=>if let Err(error)=runtime.refresh(&conn).await{eprintln!("{error}");},
        }
    }
    Ok(())
}
#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
