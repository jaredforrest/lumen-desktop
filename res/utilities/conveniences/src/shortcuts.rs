use super::{Read, Result, UnixStream, Value, Write, env, output};

pub(super) fn receive(stream: &mut UnixStream) -> Result<(u32, Value)> {
    let mut header = [0_u8; 14];
    stream.read_exact(&mut header).map_err(|e| e.to_string())?;
    if &header[..6] != b"i3-ipc" {
        return Err("Invalid Sway IPC message".into());
    }
    let size = u32::from_le_bytes([header[6], header[7], header[8], header[9]]) as usize;
    let kind = u32::from_le_bytes([header[10], header[11], header[12], header[13]]);
    if size > 16 * 1024 * 1024 {
        return Err("Invalid Sway IPC message".into());
    }
    let mut body = vec![0_u8; size];
    stream.read_exact(&mut body).map_err(|e| e.to_string())?;
    Ok((
        kind,
        serde_json::from_slice(&body).map_err(|e| e.to_string())?,
    ))
}
fn subscribe() -> Result<UnixStream> {
    let socket = env::var("SWAYSOCK").map_err(|e| e.to_string())?;
    let mut events = UnixStream::connect(socket).map_err(|e| e.to_string())?;
    let payload = b"[\"workspace\"]";
    events.write_all(b"i3-ipc").map_err(|e| e.to_string())?;
    events
        .write_all(&(payload.len() as u32).to_le_bytes())
        .map_err(|e| e.to_string())?;
    events
        .write_all(&2_u32.to_le_bytes())
        .map_err(|e| e.to_string())?;
    events.write_all(payload).map_err(|e| e.to_string())?;
    let (kind, first) = receive(&mut events)?;
    if kind != 2 || first["success"] != true {
        return Err("Sway subscription failed".into());
    }
    Ok(events)
}
pub(super) fn shortcuts_watch() -> Result<()> {
    let wrapper = env::var("LUMEN_UTILITIES_WRAPPER").map_err(|e| e.to_string())?;
    let commands = [
        ("XF86EmojiPicker", "characters"),
        ("Control+Mod4+space", "characters"),
        ("Mod4+period", "characters"),
        ("Print", "capture"),
        ("Mod4+Shift+r", "record"),
    ]
    .map(|(key, action)| format!("bindsym {key} exec {wrapper} {action}"))
    .join("; ");
    let apply = || -> Result<()> {
        let replies: Value = serde_json::from_str(&output("swaymsg", &["-r", &commands])?)
            .map_err(|e| e.to_string())?;
        if !replies
            .as_array()
            .is_some_and(|items| items.iter().all(|item| item["success"] == true))
        {
            return Err("Shortcut activation failed".into());
        }
        println!("Lumen shortcuts applied");
        Ok(())
    };
    let mut events = subscribe()?;
    apply()?;
    loop {
        let (kind, event) = receive(&mut events)?;
        if kind == 0x8000_0000 && event["change"] == "reload" {
            apply()?;
        }
    }
}
