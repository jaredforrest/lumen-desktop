use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs;
use std::sync::{Arc, Mutex, Weak};
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::OwnedValue;

const NAME: &str = "org.freedesktop.impl.portal.PermissionStore";
const PATH: &str = "/org/freedesktop/impl/portal/PermissionStore";
type Entries = BTreeMap<String, BTreeMap<String, BTreeMap<String, Vec<String>>>>;
type Permissions = HashMap<String, Vec<String>>;
type AppResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop")]
enum ProviderError {
    #[zbus(name = "portal.Error.NotFound")]
    NotFound(String),
    #[zbus(name = "DBus.Error.AccessDenied")]
    AccessDenied(String),
    #[zbus(name = "DBus.Error.UnknownMethod")]
    UnknownMethod(String),
    #[zbus(name = "DBus.Error.InvalidArgs")]
    InvalidArgs(String),
    #[zbus(name = "DBus.Error.Failed")]
    Failed(String),
}

fn metadata(value: &str) -> Result<OwnedValue, ProviderError> {
    OwnedValue::try_from(zbus::zvariant::Value::new(value))
        .map_err(|error| ProviderError::Failed(error.to_string()))
}

struct State {
    version: u32,
    ignore: bool,
    blocked: String,
    tables: Entries,
    calls: Vec<Json>,
}

impl State {
    fn new() -> Self {
        let mut tables = Entries::new();
        for (table, resource, app, values) in [
            ("devices", "camera", "org.example.First", vec!["yes"]),
            ("devices", "camera", "org.example.Second", vec!["no"]),
            ("devices", "camera", "", vec!["yes"]),
            ("screenshot", "screenshot", "org.example.First", vec!["ask"]),
            (
                "screenshot",
                "screenshot",
                "org.example.Unknown",
                vec!["future-format"],
            ),
            (
                "screencast",
                "private-restore-resource-one",
                "org.example.First",
                vec!["yes"],
            ),
            (
                "screencast",
                "private-restore-resource-two",
                "org.example.First",
                vec!["yes"],
            ),
            (
                "remote-desktop",
                "private-remote-resource",
                "org.example.Second",
                vec!["yes"],
            ),
        ] {
            tables
                .entry(table.into())
                .or_default()
                .entry(resource.into())
                .or_default()
                .insert(app.into(), values.into_iter().map(str::to_owned).collect());
        }
        Self {
            version: 2,
            ignore: false,
            blocked: String::new(),
            tables,
            calls: Vec::new(),
        }
    }

    fn entry(&self, table: &str, resource: &str) -> Result<Permissions, ProviderError> {
        if table == self.blocked {
            return Err(ProviderError::AccessDenied("Fixture policy denied".into()));
        }
        self.tables
            .get(table)
            .and_then(|resources| resources.get(resource))
            .map(|entry| {
                entry
                    .iter()
                    .map(|(app, values)| (app.clone(), values.clone()))
                    .collect()
            })
            .ok_or_else(|| ProviderError::NotFound("No entry".into()))
    }
}

#[derive(Clone)]
struct Store {
    state: Arc<Mutex<State>>,
    // The object server owns Store, and a SignalEmitter owns its connection.
    // Keep the emitter alive in main without forming an ownership cycle.
    emitter: Weak<SignalEmitter<'static>>,
}

#[derive(Clone)]
struct Control(Arc<Mutex<State>>);

#[interface(name = "org.example.PermissionFixture")]
impl Control {
    fn dump(&self) -> String {
        let state = self.0.lock().unwrap();
        json!({"tables": state.tables, "calls": state.calls}).to_string()
    }

    fn configure(&self, version: u32, ignore: bool, blocked: &str) {
        let mut state = self.0.lock().unwrap();
        state.version = version;
        state.ignore = ignore;
        state.blocked = blocked.into();
    }
}

#[tokio::main]
async fn main() -> AppResult<()> {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--ready")) {
        return Err("Usage: lumen-portal-permission-provider-fixture --ready PATH".into());
    }
    let ready = args.next().ok_or("Missing ready path")?;
    if args.next().is_some() {
        return Err("Unexpected argument".into());
    }
    let state = Arc::new(Mutex::new(State::new()));
    let connection = zbus::Connection::session().await?;
    let emitter = Arc::new(SignalEmitter::new(&connection, PATH)?);
    let store = Store {
        state: state.clone(),
        emitter: Arc::downgrade(&emitter),
    };
    let server = connection.object_server();
    server.at(PATH, store).await?;
    server.at(PATH, Control(state)).await?;
    // Make the bus name visible only once both interfaces are ready.
    connection.request_name(NAME).await?;
    fs::write(ready, "ready")?;
    std::future::pending::<()>().await;
    Ok(())
}
mod store;
