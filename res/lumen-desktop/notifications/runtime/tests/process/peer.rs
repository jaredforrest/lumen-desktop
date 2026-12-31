use super::{
    Arc, AtomicBool, AtomicI64, Duration, Mutex, Ordering, PathBuf, Read, UnixListener,
    UnixStream, Value, Write, fs, json, thread,
};
fn frame(stream: &mut UnixStream, kind: u32, payload: &Value) {
    let body = payload.to_string();
    let mut header = b"i3-ipc".to_vec();
    header.extend_from_slice(&(body.len() as u32).to_le_bytes());
    header.extend_from_slice(&kind.to_le_bytes());
    stream.write_all(&header).unwrap();
    stream.write_all(body.as_bytes()).unwrap();
}
pub(super) struct LockPeer {
    path: PathBuf,
    stopped: Arc<AtomicBool>,
    locked: Arc<AtomicBool>,
    revision: Arc<AtomicI64>,
    subscribers: Arc<Mutex<Vec<UnixStream>>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl LockPeer {
    pub(super) fn new(path: PathBuf) -> Self {
        let listener = UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let stopped = Arc::new(AtomicBool::new(false));
        let locked = Arc::new(AtomicBool::new(false));
        let revision = Arc::new(AtomicI64::new(0));
        let subscribers = Arc::new(Mutex::new(Vec::new()));
        let worker = {
            let stopped = stopped.clone();
            let locked = locked.clone();
            let revision = revision.clone();
            let subscribers = subscribers.clone();
            thread::spawn(move || {
                while !stopped.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let mut header = [0u8; 14];
                            if stream.read_exact(&mut header).is_err() || &header[..6] != b"i3-ipc"
                            {
                                continue;
                            }
                            let size =
                                u32::from_le_bytes(header[6..10].try_into().unwrap()) as usize;
                            let kind = u32::from_le_bytes(header[10..14].try_into().unwrap());
                            if size > 65536 {
                                continue;
                            }
                            let mut payload = vec![0u8; size];
                            if stream.read_exact(&mut payload).is_err() {
                                continue;
                            }
                            let answer = if kind == 2 {
                                json!({"success":true})
                            } else {
                                json!({"lumen_session_lock":{"version":1,"available":true,
                                    "locked":locked.load(Ordering::Relaxed),
                                        "revision":revision.load(Ordering::Relaxed)}})
                            };
                            frame(&mut stream, kind, &answer);
                            if kind == 2 {
                                subscribers.lock().unwrap().push(stream);
                            }
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(10))
                        }
                        Err(_) => break,
                    }
                }
            })
        };
        Self {
            path,
            stopped,
            locked,
            revision,
            subscribers,
            worker: Some(worker),
        }
    }
    pub(super) fn set(&self, locked: bool, revision: i64) {
        self.locked.store(locked, Ordering::Relaxed);
        self.revision.store(revision, Ordering::Relaxed);
        for subscriber in self.subscribers.lock().unwrap().iter_mut() {
            frame(subscriber, 0x80000007, &json!({}));
        }
    }
}
impl Drop for LockPeer {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.subscribers.lock().unwrap().clear();
        if let Some(worker) = self.worker.take() {
            worker.join().unwrap();
        }
        let _ = fs::remove_file(&self.path);
    }
}
