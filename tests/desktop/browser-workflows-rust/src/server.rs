use crate::{Result, fail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

mod http;
use http::handle;
const PAGE: &[u8] = concat!(
    include_str!("../page.html"),
    "<script>",
    include_str!(concat!(env!("OUT_DIR"), "/page.js")),
    "</script>"
)
.as_bytes();
const DOWNLOAD_CHUNK: &[u8] = b"Local disposable download.\n";
pub fn payload() -> Vec<u8> {
    DOWNLOAD_CHUNK.repeat(8192 * 8)
}
pub fn digest() -> String {
    format!("{:x}", Sha256::digest(payload()))
}
#[derive(Clone)]
pub struct Gate(Arc<(Mutex<bool>, Condvar)>);
impl Gate {
    pub fn open(&self) {
        let (lock, signal) = &*self.0;
        *lock.lock().unwrap() = true;
        signal.notify_all();
    }
    fn wait(&self, stopping: &AtomicBool) {
        let (lock, signal) = &*self.0;
        let mut open = lock.lock().unwrap();
        while !*open && !stopping.load(Ordering::SeqCst) {
            open = signal
                .wait_timeout(open, Duration::from_millis(50))
                .unwrap()
                .0;
        }
    }
}
pub struct FixtureServer {
    origin: String,
    fixed: Gate,
    cancel: Gate,
    requests: Arc<Mutex<Vec<Value>>>,
    stopping: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
impl FixtureServer {
    pub fn start() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let origin = format!("http://127.0.0.1:{port}");
        let fixed = Gate(Arc::new((Mutex::new(false), Condvar::new())));
        let cancel = Gate(Arc::new((Mutex::new(false), Condvar::new())));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stopping = Arc::new(AtomicBool::new(false));
        let server_requests = requests.clone();
        let server_stopping = stopping.clone();
        let server_fixed = fixed.clone();
        let server_cancel = cancel.clone();
        let thread = thread::spawn(move || {
            let mut clients = Vec::new();
            while !server_stopping.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let req = server_requests.clone();
                        let stop = server_stopping.clone();
                        let fixed = server_fixed.clone();
                        let cancel = server_cancel.clone();
                        clients.push(thread::spawn(move || {
                            let _ = handle(stream, port, req, stop, (fixed, cancel));
                        }));
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(_) => break,
                }
            }
            for client in clients {
                let _ = client.join();
            }
        });
        Ok(Self {
            origin,
            fixed,
            cancel,
            requests,
            stopping,
            thread: Some(thread),
        })
    }
    pub fn origin(&self) -> &str {
        &self.origin
    }
    pub fn gate(&self, name: &str) -> Result<Gate> {
        match name {
            "fixed" => Ok(self.fixed.clone()),
            "cancel" => Ok(self.cancel.clone()),
            _ => Err(fail("unknown download gate")),
        }
    }
    pub fn snapshot(&self) -> Vec<Value> {
        self.requests.lock().unwrap().clone()
    }
    pub fn close(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.fixed.open();
        self.cancel.open();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
impl Drop for FixtureServer {
    fn drop(&mut self) {
        self.close();
    }
}
