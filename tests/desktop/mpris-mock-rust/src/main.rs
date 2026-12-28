//! Private, replaceable MPRIS players for native media-control acceptance.
mod review_bluetooth;
use serde_json::{Map, Value as Json, json};
use std::collections::HashMap;
use std::env;
use std::error::Error;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};
const ROOT: &str = "org.mpris.MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PATH: &str = "/org/mpris/MediaPlayer2";
const CONTROL_NAME: &str = "org.lumen.MediaFixture";
const CONTROL_PATH: &str = "/org/lumen/MediaFixture";
type AppResult<T> = std::result::Result<T, Box<dyn Error>>;
fn failed(error: impl ToString) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(error.to_string())
}
use metadata::{default_properties, metadata, owned};
#[derive(Clone)]
struct Recorder {
    calls: Arc<Mutex<Vec<Json>>>,
    path: PathBuf,
}
impl Recorder {
    fn record(&self, name: &str, generation: u64, method: &str, args: Vec<Json>) {
        let row = json!({"name":name,"generation":generation,"method":method,"args":args});
        self.calls.lock().unwrap().push(row.clone());
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .unwrap();
        writeln!(file, "{}", row).unwrap();
    }
}
struct PlayerData {
    name: String,
    generation: u64,
    identity: String,
    identity_held: AtomicBool,
    identity_ready: tokio::sync::Notify,
    properties: Mutex<Map<String, Json>>,
    recorder: Recorder,
}
impl PlayerData {
    fn get(&self, key: &str) -> Json {
        self.properties
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .unwrap_or(Json::Null)
    }
    fn text(&self, key: &str) -> String {
        self.get(key).as_str().unwrap_or("").to_owned()
    }
    fn boolean(&self, key: &str) -> bool {
        self.get(key).as_bool().unwrap_or(false)
    }
    fn real(&self, key: &str) -> f64 {
        self.get(key).as_f64().unwrap_or(0.)
    }
    fn integer(&self, key: &str) -> i64 {
        self.get(key).as_i64().unwrap_or(0)
    }
    fn configure(&self, values: &Map<String, Json>) {
        let mut properties = self.properties.lock().unwrap();
        for (key, value) in values {
            if value.is_null() {
                properties.remove(key);
            } else {
                properties.insert(key.clone(), value.clone());
            }
        }
    }
    fn record(&self, method: &str, args: Vec<Json>) {
        self.recorder
            .record(&self.name, self.generation, method, args);
    }
}
#[derive(Clone)]
struct Root(Arc<PlayerData>);
#[derive(Clone)]
struct Player(Arc<PlayerData>);
struct Entry {
    data: Arc<PlayerData>,
    connection: zbus::Connection,
}
struct State {
    next_generation: u64,
    players: HashMap<String, Entry>,
}
#[derive(Clone)]
struct Control {
    state: Arc<Mutex<State>>,
    recorder: Recorder,
}
#[tokio::main]
async fn main() -> AppResult<()> {
    let mut arguments = env::args_os().skip(1);
    if arguments.next().is_some() {
        return Err("Unexpected MPRIS fixture argument".into());
    }
    let path = PathBuf::from(env::var("LUMEN_MPRIS_CALLS")?);
    let recorder = Recorder {
        calls: Arc::new(Mutex::new(Vec::new())),
        path,
    };
    let control = Control {
        state: Arc::new(Mutex::new(State {
            next_generation: 0,
            players: HashMap::new(),
        })),
        recorder,
    };
    let builder = zbus::connection::Builder::session()?
        .name(CONTROL_NAME)?
        .serve_at(CONTROL_PATH, control)?;
    let builder = if env::var("LUMEN_REVIEW_BLUETOOTH").as_deref() == Ok("1") {
        builder
            .name("org.bluez")?
            .serve_at("/", zbus::fdo::ObjectManager)?
            .serve_at(
                "/org/bluez/hci0",
                review_bluetooth::Adapter { powered: true },
            )?
            .serve_at(
                "/org/bluez/hci0/dev_02_00_00_00_00_02",
                review_bluetooth::Headphones,
            )?
            .serve_at(
                "/org/bluez/hci0/dev_02_00_00_00_00_02",
                review_bluetooth::Battery,
            )?
    } else {
        builder
    };
    let _connection = builder.build().await?;
    std::future::pending::<()>().await;
    Ok(())
}
mod control;
mod metadata;
mod player;
mod root;
