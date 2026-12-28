use super::*;
fn query_kind(stream: &mut std::os::unix::net::UnixStream) -> std::io::Result<u32> {
    let mut header = [0; 14];
    stream.read_exact(&mut header)?;
    assert_eq!(&header[..6], b"i3-ipc");
    let size = u32::from_le_bytes(header[6..10].try_into().unwrap()) as usize;
    assert!(size <= 65536);
    let mut payload = vec![0; size];
    stream.read_exact(&mut payload)?;
    Ok(u32::from_le_bytes(header[10..14].try_into().unwrap()))
}
pub(super) fn start(
    listener: UnixListener,
    provider_tree: Arc<Mutex<Value>>,
    provider_commands: Arc<AtomicUsize>,
    tree_injection: Arc<AtomicBool>,
    command_injection: Arc<AtomicBool>,
    events_tx: mpsc::Sender<UnixStream>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let accept = || accept(&listener);
        let mut events = accept();
        events
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        assert_eq!(receive(&mut events).unwrap().0, 2);
        send(&mut events, 2, "{\"success\":true}").unwrap();
        let mut injected_events = events.try_clone().unwrap();
        events_tx.send(events).unwrap();
        let mut query = accept();
        query
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        while let Ok(kind) = query_kind(&mut query) {
            let reply = match kind {
                7 => json!({"native_focus_guard":2}),
                4 => {
                    inject(
                        &tree_injection,
                        &mut injected_events,
                        ["title", "new", "close"],
                    );
                    provider_tree.lock().unwrap().clone()
                }
                0 => {
                    provider_commands.fetch_add(1, Ordering::SeqCst);
                    inject(
                        &command_injection,
                        &mut injected_events,
                        ["focus", "new", "close"],
                    );
                    json!([{"success":true}])
                }
                _ => panic!("Unexpected provider query"),
            };
            if send(&mut query, kind, &reply.to_string()).is_err() {
                break;
            }
        }
    })
}
fn inject(flag: &AtomicBool, stream: &mut UnixStream, changes: [&str; 3]) {
    if flag.swap(false, Ordering::SeqCst) {
        for change in changes {
            send(
                stream,
                0x8000_0003,
                &json!({"change":change,"container":{}}).to_string(),
            )
            .unwrap();
        }
    }
}
fn accept(listener: &UnixListener) -> UnixStream {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        match listener.accept() {
            Ok((stream, _)) => return stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "bounded provider connection");
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("{e}"),
        }
    }
}
