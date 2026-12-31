use super::{Duration, Instant, Path, Read, Result, Row, UnixStream, Value, Write, matching, tree};
pub(super) fn send(stream: &mut UnixStream, kind: u32, value: &str) -> Result<()> {
    let mut packet = Vec::with_capacity(14 + value.len());
    packet.extend_from_slice(b"i3-ipc");
    packet.extend_from_slice(&(value.len() as u32).to_le_bytes());
    packet.extend_from_slice(&kind.to_le_bytes());
    packet.extend_from_slice(value.as_bytes());
    stream.write_all(&packet).map_err(|error| error.to_string())
}
pub(super) fn receive(stream: &mut UnixStream) -> Result<(u32, Value)> {
    let mut header = [0_u8; 14];
    stream
        .read_exact(&mut header)
        .map_err(|error| error.to_string())?;
    if &header[..6] != b"i3-ipc" {
        return Err("Invalid IPC header".into());
    }
    let length =
        u32::from_le_bytes(header[6..10].try_into().map_err(|_| "Invalid IPC header")?) as usize;
    if length > 1024 * 1024 {
        return Err("Oversized IPC response".into());
    }
    let kind = u32::from_le_bytes(
        header[10..14]
            .try_into()
            .map_err(|_| "Invalid IPC header")?,
    );
    let mut body = vec![0_u8; length];
    stream
        .read_exact(&mut body)
        .map_err(|error| error.to_string())?;
    Ok((
        kind,
        serde_json::from_slice(&body).map_err(|_| "Invalid IPC JSON")?,
    ))
}
fn map_subscription(path: &Path) -> Result<UnixStream> {
    let mut events = UnixStream::connect(path).map_err(|error| error.to_string())?;
    events
        .set_read_timeout(Some(Duration::from_secs(4)))
        .map_err(|error| error.to_string())?;
    send(&mut events, 2, "[\"window\"]")?;
    let (kind, ack) = receive(&mut events)?;
    if kind != 2 || ack["success"] != true {
        return Err("Native map subscription rejected".into());
    }
    Ok(events)
}
pub(super) fn mapped(app: &str, title: &str, pid: u32, container: u64, path: &Path) -> Result<Row> {
    let deadline = Instant::now() + Duration::from_secs(4);
    let rows = matching(&tree()?, app, title, pid, container);
    if rows.len() == 1 {
        return Ok(rows[0].clone());
    }
    if rows.len() > 1 || container != 0 {
        return Err("Owned window is unavailable or ambiguous".into());
    }
    let mut events = map_subscription(path)?;
    loop {
        let rows = matching(&tree()?, app, title, pid, 0);
        if rows.len() == 1 {
            return Ok(rows[0].clone());
        }
        if rows.len() > 1 {
            return Err("Owned window is ambiguous".into());
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("Owned window did not map within the request budget".into());
        }
        events
            .set_read_timeout(Some(remaining))
            .map_err(|error| error.to_string())?;
        let (kind, event) = receive(&mut events)?;
        if kind != 0x8000_0003 || !event.is_object() {
            return Err("Invalid native window event".into());
        }
    }
}
