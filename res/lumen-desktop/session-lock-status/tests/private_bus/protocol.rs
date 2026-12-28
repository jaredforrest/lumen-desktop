use super::*;
pub(super) async fn expect_request(socket: &mut UnixStream, kind: u32) {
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

pub(super) async fn send(socket: &mut UnixStream, kind: u32, body: &str) {
    let mut bytes = b"i3-ipc".to_vec();
    bytes.extend_from_slice(&(body.len() as u32).to_ne_bytes());
    bytes.extend_from_slice(&kind.to_ne_bytes());
    bytes.extend_from_slice(body.as_bytes());
    socket.write_all(&bytes).await.unwrap();
}

pub(super) async fn connect(listener: &UnixListener) -> UnixStream {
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

pub(super) async fn expect_active(bus: &zbus::Connection, active: bool) {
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
