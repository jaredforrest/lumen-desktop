use super::{Duration, Path, Read, Result, UnixStream, Value, Write, connect, json};

fn config(stream: &mut UnixStream) -> Result<Value> {
    let mut header = [0u8; 14];
    header[..6].copy_from_slice(b"i3-ipc");
    header[10..].copy_from_slice(&9u32.to_le_bytes());
    stream.write_all(&header).map_err(|e| e.to_string())?;
    stream.read_exact(&mut header).map_err(|e| e.to_string())?;
    let length = u32::from_le_bytes([header[6], header[7], header[8], header[9]]) as usize;
    if &header[..6] != b"i3-ipc"
        || header[10..] != 9u32.to_le_bytes()
        || length > 4 * 1024 * 1024
    {
        return Err("Invalid compositor configuration response".into());
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).map_err(|e| e.to_string())?;
    serde_json::from_slice(&body).map_err(|e| e.to_string())
}
pub fn observe(source: &Path) -> Result<Value> {
    observe_with_timeout(source, Duration::from_millis(500))
}
pub(super) fn observe_with_timeout(source: &Path, read_timeout: Duration) -> Result<Value> {
    if !source.starts_with("/nix/store") || !source.is_file() {
        return Err("Immutable shortcut generation required".into());
    }
    let (mut stream, mut epoch) = connect()?;
    stream
        .set_read_timeout(Some(read_timeout))
        .map_err(|e| e.to_string())?;
    let config = config(&mut stream)?;
    if config.get("lumen_config_valid").is_none() {
        return Err("The running compositor lacks load validation. \
            Start a new session with the updated compositor.".into());
    }
    if config["lumen_config_valid"] != true {
        return Err("The running compositor reports configuration errors; shortcut activation is unconfirmed".into());
    }
    let generation = source.to_str().ok_or("Invalid generation path")?;
    let present = config["config"].as_str().is_some_and(|text| {
        text.lines().any(|line| {
            let words = line.split_whitespace().collect::<Vec<_>>();
            words.first() == Some(&"exec_always")
                && words
                    .iter()
                    .any(|word| word.ends_with("/bin/lumen-shortcut-runtime-witness"))
                && words
                    .last()
                    .is_some_and(|word| word.trim_matches(['\'', '"']) == generation)
        })
    });
    if !present {
        return Err("Generated shortcuts have not been loaded by this compositor".into());
    }
    if connect()?.1 != epoch {
        return Err("Compositor epoch changed during configuration observation".into());
    }
    epoch["registrySource"] = json!(generation);
    Ok(epoch)
}
