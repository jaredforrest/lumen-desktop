use super::{Duration, MAGIC, Read, Result, UnixStream, Value, Write, env};
pub(super) fn connect() -> Result<UnixStream> {
    let path = env::var("SWAYSOCK").map_err(|_| "The compositor input provider is unavailable.")?;
    if path.is_empty() {
        return Err("The compositor input provider is unavailable.".into());
    }
    let stream = UnixStream::connect(path).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    Ok(stream)
}

pub(super) fn send(stream: &mut UnixStream, kind: u32, payload: &str) -> Result<()> {
    let mut header = [0u8; 14];
    header[..6].copy_from_slice(MAGIC);
    header[6..10].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    header[10..14].copy_from_slice(&kind.to_le_bytes());
    stream.write_all(&header).map_err(|e| e.to_string())?;
    stream
        .write_all(payload.as_bytes())
        .map_err(|e| e.to_string())
}

pub(super) fn response(stream: &mut UnixStream) -> Result<(u32, Value)> {
    let mut header = [0u8; 14];
    stream.read_exact(&mut header).map_err(|e| e.to_string())?;
    let length = u32::from_le_bytes([header[6], header[7], header[8], header[9]]) as usize;
    let kind = u32::from_le_bytes([header[10], header[11], header[12], header[13]]);
    if &header[..6] != MAGIC || length > 4 * 1024 * 1024 {
        return Err("Invalid compositor response".into());
    }
    let mut payload = vec![0u8; length];
    stream.read_exact(&mut payload).map_err(|e| e.to_string())?;
    Ok((
        kind,
        serde_json::from_slice(&payload).map_err(|e| e.to_string())?,
    ))
}

pub(super) fn ipc(kind: u32, payload: &str) -> Result<Value> {
    let mut stream = connect()?;
    send(&mut stream, kind, payload)?;
    let (actual, value) = response(&mut stream)?;
    if actual != kind {
        return Err("Unexpected compositor response".into());
    }
    Ok(value)
}
