//! Exercise the installed protocol against a fake compositor and a new,
//! activation-free session bus. Never use the caller's desktop or bus address.
use std::io::{BufRead, BufReader};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tokio::time::{sleep, timeout};

const NAME: &str = "org.freedesktop.ScreenSaver";
const PATH: &str = "/org/freedesktop/ScreenSaver";
const TICK: u32 = 0x80000007;

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct PrivateDir(PathBuf);
impl Drop for PrivateDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn expect_request(socket: &mut UnixStream, kind: u32) {
    let mut header = [0; 14];
    socket.read_exact(&mut header).await.unwrap();
    assert_eq!(&header[..6], b"i3-ipc");
    assert_eq!(&header[10..], kind.to_ne_bytes());
    let size = u32::from_ne_bytes(header[6..10].try_into().unwrap());
    assert!(size < 128);
    let mut bytes = vec![0; size as usize];
    socket.read_exact(&mut bytes).await.unwrap();
    if kind == 2 {
        assert_eq!(&bytes, br#"["tick","shutdown"]"#);
    }
}

async fn send(socket: &mut UnixStream, kind: u32, body: &str) {
    let mut bytes = b"i3-ipc".to_vec();
    bytes.extend_from_slice(&(body.len() as u32).to_ne_bytes());
    bytes.extend_from_slice(&kind.to_ne_bytes());
    bytes.extend_from_slice(body.as_bytes());
    socket.write_all(&bytes).await.unwrap();
}

async fn connect(listener: &UnixListener) -> UnixStream {
    let (mut socket, _) = listener.accept().await.unwrap();
    expect_request(&mut socket, 2).await;
    send(&mut socket, 2, r#"{"success":true}"#).await;
    send(&mut socket, TICK, r#"{"first":true,"payload":""}"#).await;
    expect_request(&mut socket, 7).await;
    send(
        &mut socket,
        7,
        r#"{"lumen_session_lock":{"available":true,"locked":false,"revision":0,"version":1}}"#,
    )
    .await;
    socket
}

async fn expect_active(bus: &zbus::Connection, active: bool) {
    timeout(Duration::from_secs(3), async {
        loop {
            if let Ok(reply) = bus
                .call_method(Some(NAME), PATH, Some(NAME), "GetActive", &())
                .await
            {
                let value: bool = reply.body().deserialize().unwrap();
                if value == active {
                    return;
                }
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("GetActive did not converge");
}

#[tokio::test]
async fn recover_after_timeout_and_disconnect() {
    timeout(Duration::from_secs(18), scenario())
        .await
        .expect("fixture stalled");
}

async fn scenario() {
    let path = std::env::temp_dir().join(format!("lock-status-{}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&path)
        .unwrap();
    let dir = PrivateDir(path);
    let conf = dir.0.join("bus.conf");
    std::fs::write(
        &conf,
        r#"<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>
        <auth>EXTERNAL</auth><policy context="default"><allow own="*"/>
        <allow send_destination="*"/><allow receive_sender="*"/></policy></busconfig>"#,
    )
    .unwrap();
    let mut daemon = Process(
        Command::new("dbus-daemon")
            .arg(format!("--config-file={}", conf.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut address = String::new();
    BufReader::new(daemon.0.stdout.take().unwrap())
        .read_line(&mut address)
        .unwrap();
    let address = address.trim();
    assert!(address.starts_with("unix:"));
    let bus = zbus::connection::Builder::address(address)
        .unwrap()
        .build()
        .await
        .unwrap();
    let path = dir.0.join("sway.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let launch = || {
        Process(
            Command::new(env!("CARGO_BIN_EXE_lumen-session-lock-status"))
                .env_clear()
                .env("DBUS_SESSION_BUS_ADDRESS", address)
                .env("SWAYSOCK", &path)
                .spawn()
                .unwrap(),
        )
    };
    let _service = launch();
    let mut socket = connect(&listener).await;
    expect_active(&bus, false).await;

    let mut duplicate = launch();
    let _second = connect(&listener).await;
    while duplicate.0.try_wait().unwrap().is_none() {
        sleep(Duration::from_millis(10)).await;
    }
    assert!(!duplicate.0.wait().unwrap().success());
    expect_active(&bus, false).await;

    // A public tick is only a wake-up, even when its payload claims a release.
    send(
        &mut socket,
        TICK,
        r#"{"payload":"lumen-session-lock","locked":false}"#,
    )
    .await;
    expect_request(&mut socket, 7).await;
    send(&mut socket, TICK, r#"{"payload":"lumen-session-lock"}"#).await;
    send(
        &mut socket,
        7,
        r#"{"lumen_session_lock":{"version":1,"available":true,"revision":1,"locked":true}}"#,
    )
    .await;
    expect_active(&bus, true).await;
    send(&mut socket, TICK, r#"{"payload":"lumen-session-lock"}"#).await;
    expect_request(&mut socket, 7).await;
    send(
        &mut socket,
        7,
        r#"{"lumen_session_lock":{"version":1,"available":true,"revision":2,"locked":false}}"#,
    )
    .await;
    expect_active(&bus, false).await;

    // A live socket that never answers the state request must become locked.
    send(&mut socket, TICK, r#"{"payload":"lumen-session-lock"}"#).await;
    expect_request(&mut socket, 7).await;
    expect_active(&bus, true).await;
    let replacement = connect(&listener).await;
    expect_active(&bus, false).await;
    drop(replacement);
    expect_active(&bus, true).await;
    let mut reconnected = connect(&listener).await;
    expect_active(&bus, false).await;

    // Socket replacement invalidates even a still-responsive old connection.
    std::fs::remove_file(&path).unwrap();
    let new_listener = UnixListener::bind(&path).unwrap();
    send(
        &mut reconnected,
        TICK,
        r#"{"payload":"lumen-session-lock"}"#,
    )
    .await;
    expect_request(&mut reconnected, 7).await;
    send(
        &mut reconnected,
        7,
        r#"{"lumen_session_lock":{"version":1,"available":true,"revision":0,"locked":false}}"#,
    )
    .await;
    expect_active(&bus, true).await;
    let _current = connect(&new_listener).await;
    expect_active(&bus, false).await;
}
