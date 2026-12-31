use super::*;

impl Harness {
    pub(super) fn capture_events(
        &self,
    ) -> Result<(
        Arc<Mutex<Vec<Value>>>,
        Arc<AtomicBool>,
        thread::JoinHandle<()>,
    )> {
        let bus = self.a11y.as_ref().ok_or("AT-SPI")?;
        for event in ["object:", "window:", "focus:"] {
            self.rt.block_on(async {
                let registry = Proxy::new(
                    bus,
                    "org.a11y.atspi.Registry",
                    "/org/a11y/atspi/registry",
                    "org.a11y.atspi.Registry",
                )
                .await?;
                let result: zbus::Result<()> = registry
                    .call("RegisterEvent", &(event, Vec::<String>::new()))
                    .await;
                if result.is_err() {
                    let _: () = registry.call("RegisterEvent", &(event,)).await?;
                }
                Ok::<(), zbus::Error>(())
            })?;
        }
        let collected = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let connection = bus.clone();
        let output = Arc::clone(&collected);
        let stopped = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            let Ok(rt) = Builder::new_current_thread().enable_all().build() else {
                return;
            };
            rt.block_on(async {
                let rule = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).build();
                let Ok(mut stream) = zbus::MessageStream::for_match_rule(rule, &connection, Some(1024)).await else {
                    return; };
                let started = Instant::now();
                while !stopped.load(Ordering::Relaxed) {
                    if let Ok(Some(Ok(message))) = tokio::time::timeout(Duration::from_millis(100),
                        stream.next()).await {
                        let header = message.header();
                        let interface = header.interface().map(|v| v.to_string()).unwrap_or_default();
                        if !interface.starts_with("org.a11y.atspi.Event.") { continue; }
                        let body = String::from_utf8_lossy(message.data().bytes()).to_string();
                        let value = json!({"time":started.elapsed().as_secs_f64(), "arguments":body,
                                "sender":header.sender().map(|v| v.to_string()), "interface":interface,
                                "member":header.member().map(|v| v.to_string()),
                                "path":header.path().map(|v| v.to_string())});
                        if let Ok(mut events) = output.lock() { events.push(value); }
                    }
                }
            });
        });
        Ok((collected, stop, handle))
    }
}
