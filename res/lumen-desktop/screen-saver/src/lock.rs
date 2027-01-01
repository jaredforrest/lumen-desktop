use super::{
    AsRawFd, Duration, FileTypeExt, MAGIC, MetadataExt, Read, Result, UnixStream, Value, Write,
    env, json,
};
fn connect(path: &str) -> Result<(UnixStream, (u64, u64, i32))> {
    let before = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if !before.file_type().is_socket() {
        return Err("Not an IPC socket".into());
    }
    let stream = UnixStream::connect(path).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_millis(200)))
        .map_err(|e| e.to_string())?;
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: stream owns the socket and size bounds the kernel write to one writable ucred.
    if unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut peer).cast(),
            &raw mut size,
        )
    } != 0
        || size as usize != std::mem::size_of::<libc::ucred>()
    {
        return Err("Cannot identify IPC owner".into());
    }
    let after = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if before.dev() != after.dev()
        || before.ino() != after.ino()
        // SAFETY: geteuid takes no arguments and returns this process’s effective UID.
        || peer.uid != unsafe { libc::geteuid() }
    {
        return Err("Changed or foreign IPC socket".into());
    }
    Ok((stream, (before.dev(), before.ino(), peer.pid)))
}

fn frame(stream: &mut UnixStream, kind: u32, body: &Value) -> Result<Value> {
    let payload = body.to_string();
    let mut header = [0u8; 14];
    header[..6].copy_from_slice(MAGIC);
    header[6..10].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    header[10..14].copy_from_slice(&kind.to_le_bytes());
    stream.write_all(&header).map_err(|e| e.to_string())?;
    stream
        .write_all(payload.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.read_exact(&mut header).map_err(|e| e.to_string())?;
    let length = u32::from_le_bytes([header[6], header[7], header[8], header[9]]) as usize;
    if &header[..6] != MAGIC
        || length > 65536
        || header[10..] != kind.to_le_bytes()
    {
        return Err("Invalid IPC frame".into());
    }
    let mut response = vec![0u8; length];
    stream
        .read_exact(&mut response)
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&response).map_err(|e| e.to_string())
}

pub(super) fn lock_snapshot() -> Value {
    snapshot(env::var("SWAYSOCK"))
}

pub(super) fn snapshot(socket: std::result::Result<String, env::VarError>) -> Value {
    let unknown = || json!({"known":false,"locked":true});
    let result = (|| -> Result<Value> {
        let path = socket.map_err(|e| e.to_string())?;
        let (mut monitor, token) = connect(&path)?;
        if frame(&mut monitor, 2, &json!(["tick", "shutdown"]))?["success"] != true {
            return Err("Subscription rejected".into());
        }
        let (mut query, current) = connect(&path)?;
        if token != current {
            return Err("Changed compositor".into());
        }
        let reply = frame(&mut query, 7, &json!(""))?;
        let mut byte = [0u8; 1];
        // SAFETY: monitor stays open and recv can write at most one byte to the local array.
        let peek = unsafe {
            libc::recv(
                monitor.as_raw_fd(),
                byte.as_mut_ptr().cast(),
                1,
                libc::MSG_PEEK | libc::MSG_DONTWAIT,
            )
        };
        if peek == 0 {
            return Err("Closed event channel".into());
        }
        let value = &reply["lumen_session_lock"];
        if value["version"] != 1
            || value["available"] != true
            || !value["locked"].is_boolean()
            || value["revision"].as_i64().is_none_or(|number| number < 0)
        {
            return Err("Unknown lock authority".into());
        }
        Ok(json!({"known":true,"locked":value["locked"]}))
    })();
    result.unwrap_or_else(|_| unknown())
}
