use super::{
    MAX_WIRE, Result, Value, fields, hex, id, text, validate_destination, validate_source,
};
pub fn packet(snapshot: &Value, source: &Value, destination: &Value) -> Result<Vec<u8>> {
    fields(snapshot, &["digest", "session", "generation"])?;
    validate_source(source)?;
    validate_destination(destination)?;
    let mut wire = b"LST3".to_vec();
    header(&mut wire, snapshot)?;
    wire.extend(id(&source["id"])?.to_be_bytes());
    wire.extend((source["pid"].as_u64().unwrap() as u32).to_be_bytes());
    let foreign = text(&source["foreign"], 256)?;
    wire.extend((foreign.len() as u32).to_be_bytes());
    wire.extend(foreign.as_bytes());
    for key in ["workspace", "output"] {
        wire.extend(id(&source[key])?.to_be_bytes());
    }
    for n in source["rect"].as_array().unwrap() {
        wire.extend((n.as_i64().unwrap() as i32).to_be_bytes());
    }
    wire.extend(destination["workspace"].as_u64().unwrap_or(0).to_be_bytes());
    wire.extend(id(&destination["output"])?.to_be_bytes());
    let name = text(&destination["name"], 512)?;
    wire.extend((name.len() as u32).to_be_bytes());
    wire.extend(name.as_bytes());
    if wire.len() > MAX_WIRE {
        return Err("Captured transfer exceeds native wire budget".into());
    }
    Ok(wire)
}
pub fn command(snapshot: &Value, source: &Value, destination: &Value) -> Result<String> {
    Ok(format!(
        "lumen_space_transfer {}",
        packet(snapshot, source, destination)?
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    ))
}
fn header(wire: &mut Vec<u8>, snapshot: &Value) -> Result<()> {
    wire.extend(hex(text(&snapshot["digest"], 64)?, 32)?);
    wire.extend(hex(text(&snapshot["session"], 32)?, 16)?);
    let generation = text(&snapshot["generation"], 20)?
        .parse::<u64>()
        .map_err(|_| "Invalid native desktop generation")?;
    wire.extend(generation.to_be_bytes());
    Ok(())
}
