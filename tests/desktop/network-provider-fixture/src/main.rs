//! Anonymous loopback DAV and private GVfs acceptance for Network Locations.
use serde_json::{Value, json};
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
struct Args {
    provider: Option<PathBuf>,
    client: PathBuf,
    inside: Option<String>,
}
fn arguments() -> Result<Args> {
    let mut provider = None;
    let mut client = None;
    let mut inside = None;
    let mut values = env::args_os().skip(1);
    while let Some(option) = values.next() {
        let value = values.next().ok_or("Every option needs a value")?;
        match option.to_str() {
            Some("--provider") => provider = Some(PathBuf::from(value)),
            Some("--client") => client = Some(PathBuf::from(value)),
            Some("--inside") => inside = Some(value.into_string().map_err(|_| "Invalid URI")?),
            _ => return Err(format!("Unknown option: {}", option.to_string_lossy()).into()),
        }
    }
    Ok(Args {
        provider,
        client: client.ok_or("--client is required")?,
        inside,
    })
}
use dav::handle;
struct DavServer {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    port: u16,
}
impl DavServer {
    fn start() -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        thread::spawn(move || {
                            let _ = handle(stream);
                        });
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            stop,
            thread: Some(thread),
            port,
        })
    }
}
impl Drop for DavServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
use events::{receive, send};
fn inside(uri: &str, client: &Path) -> Result<()> {
    let mut child = Command::new(client)
        .arg("--anonymous-fixture")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().ok_or("Missing network client stdout")?;
    let (sender, receiver) = mpsc::channel::<std::result::Result<Value, String>>();
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let event = line
                .map_err(|error| error.to_string())
                .and_then(|line| serde_json::from_str(&line).map_err(|error| error.to_string()));
            if sender.send(event).is_err() {
                break;
            }
        }
    });
    let result = (|| -> Result<()> {
        let mut events = Vec::new();
        cases::reject_credentials(uri, &mut child, &receiver, &mut events)?;
        let (connection, row_count) = cases::browse(uri, &mut child, &receiver, &mut events)?;
        cases::reject_outside(&mut child, &receiver, &mut events, &connection)?;
        cases::cancel(uri, &mut child, &receiver, &mut events, &connection)?;
        cases::disconnect(&mut child, &receiver, &mut events, &connection, row_count)?;
        Ok(())
    })();
    drop(child.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(5);
    while child.try_wait()?.is_none() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    if child.try_wait()?.is_none() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let _ = reader.join();
    result
}
fn outer(args: &Args) -> Result<()> {
    let provider = args
        .provider
        .as_ref()
        .ok_or("--provider is required for the outer fixture")?;
    let private = tempfile::Builder::new()
        .prefix("lumen-network-provider-")
        .tempdir()?;
    let server = DavServer::start()?;
    let config = private.path().join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth><servicedir>{}/share/dbus-1/services</servicedir><policy context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow own=\"*\"/></policy></busconfig>",
            private.path().display(),
            provider.display()
        ),
    )?;
    let root = private.path().to_str().ok_or("Non-UTF8 private path")?;
    let mut child = Command::new("dbus-run-session")
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .arg("--inside")
        .arg(format!("dav://127.0.0.1:{}/", server.port))
        .arg("--client")
        .arg(&args.client)
        .env("HOME", root)
        .env("XDG_CONFIG_HOME", root)
        .env("XDG_DATA_HOME", root)
        .env("XDG_CACHE_HOME", root)
        .env("XDG_STATE_HOME", root)
        .env("XDG_RUNTIME_DIR", root)
        .env("GIO_EXTRA_MODULES", provider.join("lib/gio/modules"))
        .env("GVFS_DISABLE_FUSE", "1")
        .env("XDG_DATA_DIRS", provider.join("share"))
        .env("GIO_USE_VFS", "gvfs")
        .process_group(0)
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(format!("Private DAV fixture exited {status}").into())
            };
        }
        if Instant::now() >= deadline {
            unsafe {
                libc::killpg(child.id() as i32, libc::SIGKILL);
            }
            let _ = child.wait();
            return Err("Private DAV fixture timed out".into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}
fn main() {
    let result = arguments().and_then(|args| match &args.inside {
        Some(uri) => inside(uri, &args.client),
        None => outer(&args),
    });
    if let Err(error) = result {
        eprintln!("Network provider fixture failed: {error}");
        std::process::exit(1);
    }
}
mod cases;
mod dav;
mod events;
