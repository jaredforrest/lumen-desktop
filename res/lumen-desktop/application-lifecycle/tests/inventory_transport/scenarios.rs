use super::*;
pub(super) fn observed(
    broker: &mut Broker,
    commands: &AtomicUsize,
    events_rx: mpsc::Receiver<UnixStream>,
    request: &impl Fn(&str, Value) -> Value,
    observation: &Value,
) -> (UnixStream, Value) {
    let Broker { input, rx, .. } = broker;
    let mut invoke = |id: &str, witness: Value| {
        writeln!(input, "{}", request(id, witness)).unwrap();
        input.flush().unwrap();
        wait_value(&rx, |v| v["result"]["nativeFocus"]["requestId"] == id)
    };
    let old = observation["inventoryWitness"].clone();
    assert_eq!(
        invoke("valid", old.clone())["result"]["nativeFocus"]["requested"],
        true
    );
    assert_eq!(commands.load(Ordering::SeqCst), 1);
    assert_eq!(
        invoke("missing", Value::Null)["result"]["nativeFocus"]["requested"],
        false
    );
    let mut changed = old.clone();
    changed["digest"] = json!("0".repeat(64));
    assert_eq!(
        invoke("changed", changed)["result"]["nativeFocus"]["requested"],
        false
    );
    assert_eq!(commands.load(Ordering::SeqCst), 1);
    // An unrelated new view followed by restoration is observed before dispatch.
    let mut events = events_rx.recv_timeout(Duration::from_secs(8)).unwrap();
    change_membership(&mut events);
    let observed = wait_value(&rx, |v| {
        v["nativeObservation"]["inventoryWitness"]["revision"]
            .as_u64()
            .is_some_and(|r| r > old["revision"].as_u64().unwrap())
    });
    assert_eq!(
        observed["nativeObservation"]["inventoryWitness"]["digest"],
        old["digest"]
    );
    assert_eq!(
        invoke("observed-aba", old)["result"]["nativeFocus"]["requested"],
        false
    );
    assert_eq!(commands.load(Ordering::SeqCst), 1);
    drop(invoke);
    (events, observed)
}
fn pause(broker: &Owned) {
    // Pause the actual broker so both IPC events and stdin are readable in the
    // same poll iteration. Event priority must invalidate the fresh witness.
    assert_eq!(
        unsafe { libc::kill(broker.0.id() as i32, libc::SIGSTOP) },
        0
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let status = fs::read_to_string(format!("/proc/{}/status", broker.0.id())).unwrap();
        if status
            .lines()
            .any(|line| line.starts_with("State:") && line.contains("T (stopped)"))
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Broker did not stop before queue proof"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}
fn queue(events: &mut UnixStream) {
    for change in ["title", "focus"] {
        send(
            events,
            0x8000_0003,
            &json!({"change":change,"container":{}}).to_string(),
        )
        .unwrap();
    }
    send(events, 0x8000_0003, "{\"change\":\"new\",\"container\":{}}").unwrap();
    send(
        events,
        0x8000_0003,
        "{\"change\":\"close\",\"container\":{}}",
    )
    .unwrap();
}
pub(super) fn queued(
    transport: &mut Broker,
    commands: &AtomicUsize,
    events: &mut UnixStream,
    request: &impl Fn(&str, Value) -> Value,
    observed: &Value,
) -> Value {
    let Broker {
        process: broker,
        rx,
        input,
    } = transport;
    pause(broker);
    queue(events);
    writeln!(
        input,
        "{}",
        request(
            "queued-aba",
            observed["nativeObservation"]["inventoryWitness"].clone()
        )
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        request(
            "queued-second",
            observed["nativeObservation"]["inventoryWitness"].clone()
        )
    )
    .unwrap();
    input.flush().unwrap();
    assert_eq!(
        unsafe { libc::kill(broker.0.id() as i32, libc::SIGCONT) },
        0
    );
    let queued = wait_value(&rx, |v| {
        v["result"]["nativeFocus"]["requestId"] == "queued-aba"
    });
    assert_eq!(queued["result"]["nativeFocus"]["requested"], false);
    assert_eq!(commands.load(Ordering::SeqCst), 1);
    let second = wait_value(&rx, |v| {
        v["result"]["nativeFocus"]["requestId"] == "queued-second"
    });
    assert_eq!(second["result"]["nativeFocus"]["requested"], false);
    second
}
pub(super) fn buffered(
    broker: &mut Broker,
    signals: &Signals,
    request: &impl Fn(&str, Value) -> Value,
    second: &Value,
) -> Value {
    let Broker { input, rx, .. } = broker;
    let Signals {
        commands,
        inject_tree,
        inject_command,
    } = signals;
    inject_tree.store(true, Ordering::SeqCst);
    writeln!(
        input,
        "{}",
        request(
            "barrier",
            second["nativeObservation"]["inventoryWitness"].clone()
        )
    )
    .unwrap();
    input.flush().unwrap();
    let barrier = wait_value(&rx, |v| {
        v["result"]["nativeFocus"]["requestId"] == "barrier"
    });
    assert_eq!(barrier["result"]["nativeFocus"]["requested"], false);
    assert_eq!(commands.load(Ordering::SeqCst), 1);
    inject_command.store(true, Ordering::SeqCst);
    let fresh = barrier["nativeObservation"]["inventoryWitness"].clone();
    writeln!(
        input,
        "{}\n{}",
        request("buffered-first", fresh.clone()),
        request("buffered-second", fresh)
    )
    .unwrap();
    input.flush().unwrap();
    let first = wait_value(&rx, |v| {
        v["result"]["nativeFocus"]["requestId"] == "buffered-first"
    });
    assert_eq!(first["result"]["nativeFocus"]["requested"], true);
    let second = wait_value(&rx, |v| {
        v["result"]["nativeFocus"]["requestId"] == "buffered-second"
    });
    assert_eq!(second["result"]["nativeFocus"]["requested"], false);
    assert_eq!(commands.load(Ordering::SeqCst), 2);
    second
}
fn change_membership(events: &mut UnixStream) {
    for change in ["title", "focus"] {
        send(
            events,
            0x8000_0003,
            &json!({"change":change,"container":{}}).to_string(),
        )
        .unwrap();
    }
    send(events, 0x8000_0003, "{\"change\":\"new\",\"container\":{}}").unwrap();
}
