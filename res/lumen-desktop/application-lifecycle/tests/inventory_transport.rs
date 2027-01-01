//! Real broker stdin/stdout and IPC framing against an explicitly fake provider.
//! This proves request ownership and refusal; it does not prove compositor guards.
use lumen_application_lifecycle::{receive, send};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::{fs::PermissionsExt, net::UnixListener},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
#[derive(Default)]
struct Signals {
    commands: AtomicUsize,
    inject_tree: AtomicBool,
    inject_command: AtomicBool,
}

struct Broker {
    process: Owned,
    input: ChildStdin,
    rx: mpsc::Receiver<Value>,
}

struct Owned(Child);
impl Drop for Owned {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
use std::{os::unix::net::UnixStream, process::ChildStdin};
#[path = "inventory_transport/provider.rs"]
mod provider;
#[path = "inventory_transport/scenarios.rs"]
mod scenarios;
fn wait_value(rx: &mpsc::Receiver<Value>, predicate: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let value = rx
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("bounded broker reply");
        if predicate(&value) {
            return value;
        }
    }
}
#[test]
fn real_broker_requires_current_inventory_and_observed_revision_before_dispatch() {
    let owner = Owned(Command::new("sleep").arg("30").spawn().unwrap());
    let directory =
        std::env::temp_dir().join(format!("lumen-inventory-wire-{}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    let socket = directory.join("provider.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    let node = json!({"id":11,"type":"con","pid":owner.0.id(),"app_id":"fixture.native","name":"Owned fixture",
            "shell":"xdg_shell","window":null,"foreign_toplevel_identifier":"owned-surface","focused":true,
            "lumen_state":{"version":1,"hidden":false,"minimised":false,"restore_workspace":"one"},
            "lumen_relationships":{"version":1,"parent_supported":true,"parent":null,"modal":null}});
    let tree = Arc::new(Mutex::new(
        json!({"type":"root","nodes":[{"type":"workspace","name":"one","nodes":[node]}]}),
    ));
    let signals = Arc::new(Signals::default());
    let (events_tx, events_rx) = mpsc::channel();
    let provider = provider::start(listener, tree, signals.clone(), events_tx);
    let (mut broker, reader) = launch(&socket, &directory);
    let events = exercise(&mut broker, events_rx, &signals);
    drop(broker.input);
    drop(broker.process);
    drop(events);
    provider.join().unwrap();
    reader.join().unwrap();
    fs::remove_dir_all(directory).unwrap();
}
fn launch(
    socket: &std::path::Path,
    directory: &std::path::Path,
) -> (Broker, std::thread::JoinHandle<()>) {
    let mut broker = Owned(
        Command::new(env!("CARGO_BIN_EXE_lumen-application-lifecycle"))
            .env("SWAYSOCK", &socket)
            .env("XDG_RUNTIME_DIR", &directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let input = broker.0.stdin.take().unwrap();
    let output = broker.0.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            let Ok(line) = line else { break };
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                if tx.send(value).is_err() {
                    break;
                }
            }
        }
    });
    (
        Broker {
            process: broker,
            input,
            rx,
        },
        reader,
    )
}
fn exercise(
    broker: &mut Broker,
    events_rx: mpsc::Receiver<UnixStream>,
    signals: &Signals,
) -> UnixStream {
    let initial = wait_value(&broker.rx, |v| {
        v["nativeObservation"]["captures"]
            .as_array()
            .is_some_and(|a| a.len() == 1)
    });
    let observation = initial["nativeObservation"].clone();
    let request = |id: &str, witness: Value| {
        json!({"action":"focus_native","requestId":id,
            "capture":observation["captures"][0],"initialFocus":observation["source"],"switchSpace":true,
            "inventoryWitness":witness})
    };
    let (mut events, observed) =
        scenarios::observed(broker, &signals.commands, events_rx, &request, &observation);
    let second = scenarios::queued(broker, &signals.commands, &mut events, &request, &observed);
    let second = scenarios::buffered(broker, signals, &request, &second);
    let Broker { input, rx, .. } = broker;
    // An incomplete queued event must retire the real observer before a later
    // native command; header waiting cannot block forever or skip the stream.
    events.write_all(b"i3-").unwrap();
    writeln!(
        input,
        "{}",
        request(
            "partial-event",
            second["nativeObservation"]["inventoryWitness"].clone()
        )
    )
    .unwrap();
    input.flush().unwrap();
    wait_value(&rx, |v| v["available"] == false);
    assert_eq!(signals.commands.load(Ordering::SeqCst), 2);
    events
}
