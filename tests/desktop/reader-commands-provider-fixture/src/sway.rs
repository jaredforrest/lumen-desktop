use super::*;

fn await_disconnect(mut stream: UnixStream, stopping: Arc<AtomicBool>) {
    let mut byte = [0u8; 1];
    while !stopping.load(Ordering::Relaxed) {
        match stream.read(&mut byte) {
            Ok(0) => break,
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => break,
            _ => {}
        }
    }
}

fn serve_ipc(mut stream: UnixStream, root: PathBuf, stopping: Arc<AtomicBool>) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_millis(100)))?;
    let mut header = [0u8; 14];
    stream.read_exact(&mut header)?;
    if &header[..6] != b"i3-ipc" {
        return Err("Wrong IPC magic".into());
    }
    let length = u32::from_le_bytes(header[6..10].try_into()?) as usize;
    let kind = u32::from_le_bytes(header[10..14].try_into()?);
    if length > 65536 {
        return Err("IPC request too large".into());
    }
    let mut body = vec![0u8; length];
    stream.read_exact(&mut body)?;
    let result = if kind == 2 {
        json!({"success":true})
    } else {
        let state: Value = serde_json::from_slice(&fs::read(root.join("lock.json"))?)?;
        json!({"lumen_session_lock":{"version":1,"available":state["available"],"locked":state["locked"],
                    "revision":state["revision"]}})
    };
    let payload = result.to_string();
    header[6..10].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    stream.write_all(&header)?;
    stream.write_all(payload.as_bytes())?;
    if kind == 2 {
        await_disconnect(stream, stopping);
    }
    Ok(())
}

impl SwayServer {
    pub(super) fn start(root: &Path) -> Result<Self> {
        let listener = UnixListener::bind(root.join("ipc.sock"))?;
        listener.set_nonblocking(true)?;
        let stopping = Arc::new(AtomicBool::new(false));
        let peers = Arc::new(Mutex::new(Vec::new()));
        let control = stopping.clone();
        let handles = peers.clone();
        let root = root.to_path_buf();
        let worker = thread::spawn(move || {
            while !control.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let root = root.clone();
                        let stop = control.clone();
                        handles.lock().unwrap().push(thread::spawn(move || {
                            let _ = serve_ipc(stream, root, stop);
                        }));
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            stopping,
            worker: Some(worker),
            peers,
        })
    }
}
impl Drop for SwayServer {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        for peer in self.peers.lock().unwrap().drain(..) {
            let _ = peer.join();
        }
    }
}
