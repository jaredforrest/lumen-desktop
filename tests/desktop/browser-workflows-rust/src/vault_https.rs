//! Bounded loopback HTTPS front end for a disposable compatibility server.
use crate::{Result, fail};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection, StreamOwned,
};
use std::fs::File;
use std::io::{BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

mod request;
use request::read_request;
mod backend;
use backend::forward;
const READ_TIMEOUT: Duration = Duration::from_secs(2);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(3);

fn certificate(path: &Path) -> Result<Vec<CertificateDer<'static>>> {
    Ok(
        rustls_pemfile::certs(&mut BufReader::new(File::open(path)?))
            .collect::<std::io::Result<Vec<_>>>()?,
    )
}
fn key(path: &Path) -> Result<PrivateKeyDer<'static>> {
    rustls_pemfile::private_key(&mut BufReader::new(File::open(path)?))?
        .ok_or_else(|| fail("Disposable TLS key missing"))
}
fn config(cert: &Path, key_path: &Path) -> Result<Arc<ServerConfig>> {
    let provider = rustls::crypto::ring::default_provider();
    let config = ServerConfig::builder_with_provider(provider.into())
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certificate(cert)?, key(key_path)?)?;
    Ok(Arc::new(config))
}
pub fn client_config(cert: &Path) -> Result<Arc<ClientConfig>> {
    let mut roots = RootCertStore::empty();
    for cert in certificate(cert)? {
        roots.add(cert)?;
    }
    let provider = rustls::crypto::ring::default_provider();
    Ok(Arc::new(
        ClientConfig::builder_with_provider(provider.into())
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_no_client_auth(),
    ))
}
pub fn connect(config: Arc<ClientConfig>) -> Result<StreamOwned<ClientConnection, TcpStream>> {
    let socket = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], 8237)),
        Duration::from_secs(2),
    )?;
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    let name = rustls::pki_types::ServerName::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST).into());
    Ok(StreamOwned::new(
        ClientConnection::new(config, name)?,
        socket,
    ))
}
fn worker(socket: TcpStream, config: Arc<ServerConfig>) -> Result<()> {
    socket.set_read_timeout(Some(READ_TIMEOUT))?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut stream = StreamOwned::new(ServerConnection::new(config)?, socket);
    let request = read_request(&mut stream)?;
    let response = match forward(&request) {
        Ok(bytes) => bytes,
        Err(_) => {
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
        }
    };
    stream.write_all(&response)?;
    stream.flush()?;
    stream.conn.send_close_notify();
    stream.flush()?;
    Ok(())
}

fn serve_connection(socket: TcpStream, config: Arc<ServerConfig>) {
    let closing = socket.try_clone().ok();
    let _ = worker(socket, config);
    if let Some(socket) = closing {
        let _ = socket.shutdown(Shutdown::Both);
    }
}

pub struct PrivateHttps {
    stop: Arc<AtomicBool>,
    listener: Option<JoinHandle<()>>,
    workers: Arc<Mutex<Vec<JoinHandle<()>>>>,
    connections: Arc<Mutex<Vec<TcpStream>>>,
}
impl PrivateHttps {
    pub fn start(cert: &Path, key_path: &Path) -> Result<Self> {
        let config = config(cert, key_path)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 8237))?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let workers = Arc::new(Mutex::new(Vec::new()));
        let connections = Arc::new(Mutex::new(Vec::new()));
        let listener_handle = {
            let stop = Arc::clone(&stop);
            let workers = Arc::clone(&workers);
            let connections = Arc::clone(&connections);
            thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((socket, _)) => {
                            if stop.load(Ordering::SeqCst) {
                                break;
                            }
                            let Ok(copy) = socket.try_clone() else {
                                continue;
                            };
                            connections.lock().unwrap().push(copy);
                            let config = Arc::clone(&config);
                            let handle = thread::spawn(move || serve_connection(socket, config));
                            workers.lock().unwrap().push(handle);
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(10))
                        }
                        Err(_) => break,
                    }
                }
            })
        };
        Ok(Self {
            stop,
            listener: Some(listener_handle),
            workers,
            connections,
        })
    }
    pub fn close(&mut self) -> Result<()> {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.listener.take() {
            handle.join().map_err(|_| fail("HTTPS listener panicked"))?;
        }
        for socket in self.connections.lock().unwrap().drain(..) {
            let _ = socket.shutdown(Shutdown::Both);
        }
        let deadline = Instant::now() + CLOSE_TIMEOUT;
        while self
            .workers
            .lock()
            .unwrap()
            .iter()
            .any(|worker| !worker.is_finished())
        {
            if Instant::now() >= deadline {
                return Err(fail("Disposable HTTPS workers did not stop"));
            }
            thread::sleep(Duration::from_millis(10));
        }
        for worker in self.workers.lock().unwrap().drain(..) {
            worker.join().map_err(|_| fail("HTTPS worker panicked"))?;
        }
        Ok(())
    }
    pub fn worker_count(&self) -> usize {
        self.workers.lock().unwrap().len()
    }
    pub fn connection_count(&self) -> usize {
        self.connections.lock().unwrap().len()
    }
}
