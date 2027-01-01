use super::{
    Digest, FileTypeExt, HashSet, MAX_FRAME, MetadataExt, Path, Read, Result, Sha256, UnixStream,
    Value, Write, fs,
};
pub fn epoch(path: &Path) -> Result<String> {
    let info = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
    if !info.file_type().is_socket() || info.uid() != unsafe { libc::getuid() } {
        return Err("Compositor endpoint is not an owned socket".into());
    }
    let raw = format!(
        "{}:{}:{}",
        info.dev(),
        info.ino(),
        info.ctime() as i128 * 1_000_000_000 + info.ctime_nsec() as i128
    );
    Ok(format!("{:x}", Sha256::digest(raw.as_bytes()))[..24].to_owned())
}
pub fn send(stream: &mut UnixStream, kind: u32, value: &str) -> Result<()> {
    if value.len() > MAX_FRAME {
        return Err("Compositor request exceeds limit".into());
    }
    let mut packet = b"i3-ipc".to_vec();
    packet.extend_from_slice(&(value.len() as u32).to_le_bytes());
    packet.extend_from_slice(&kind.to_le_bytes());
    packet.extend_from_slice(value.as_bytes());
    stream.write_all(&packet).map_err(|error| error.to_string())
}
pub fn receive(stream: &mut UnixStream) -> Result<(u32, Value)> {
    let mut header = [0_u8; 14];
    stream
        .read_exact(&mut header)
        .map_err(|error| error.to_string())?;
    if &header[..6] != b"i3-ipc" {
        return Err("Invalid compositor protocol".into());
    }
    let size = u32::from_le_bytes(
        header[6..10]
            .try_into()
            .map_err(|_| "Invalid compositor protocol")?,
    ) as usize;
    if size > MAX_FRAME {
        return Err("Compositor response exceeds limit".into());
    }
    let kind = u32::from_le_bytes(
        header[10..14]
            .try_into()
            .map_err(|_| "Invalid compositor protocol")?,
    );
    let mut bytes = vec![0_u8; size];
    stream
        .read_exact(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok((
        kind,
        serde_json::from_slice(&bytes).map_err(|_| "Invalid compositor reply")?,
    ))
}
pub fn window_nodes(tree: &Value) -> Result<Vec<Value>> {
    let mut result = Vec::new();
    let mut pending = vec![tree];
    let mut seen = HashSet::new();
    while let Some(node) = pending.pop() {
        if seen.len() > 100000 {
            return Err("Compositor tree exceeds the supported limit".into());
        }
        let obj = node.as_object().ok_or("Invalid compositor tree")?;
        if let Some(id) = obj.get("id").filter(|value| !value.is_null()) {
            let id = id.as_i64().ok_or("Invalid compositor identity")?;
            if !seen.insert(id) {
                return Err("Invalid compositor identity".into());
            }
        }
        for key in ["nodes", "floating_nodes"] {
            if let Some(value) = obj.get(key) {
                pending.extend(value.as_array().ok_or("Invalid compositor children")?);
            }
        }
        if !node["app_id"].is_null() || !node["window"].is_null() || node["shell"] == "xdg_shell" {
            result.push(node.clone());
        }
    }
    Ok(result)
}
