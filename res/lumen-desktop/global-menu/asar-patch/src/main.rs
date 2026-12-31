//! Patch the pinned Electron archive, refusing layouts we do not recognize.
mod archive;
mod frames;
#[cfg(test)]
mod tests;
use archive::{append_entry, parse_header, read_data, serialize};
use frames::native_window_frames;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

const BOOTSTRAP: &[u8] =
    b"if(process.env.CODEX_MENU_ADAPTER_ROOT)require(process.env.CODEX_MENU_ADAPTER_ROOT+'/menu-adapter.cjs');\n";

fn word(raw: &[u8], start: usize) -> Result<usize, String> {
    let bytes: [u8; 4] = raw
        .get(start..start + 4)
        .ok_or("Truncated ASAR header")?
        .try_into()
        .map_err(|_| "Invalid ASAR header")?;
    Ok(u32::from_le_bytes(bytes) as usize)
}

fn entries(tree: &Value, prefix: &str, output: &mut Vec<String>) -> Result<(), String> {
    let object = tree.as_object().ok_or("Invalid ASAR file tree")?;
    for (name, node) in object {
        let path = format!("{prefix}{name}");
        if let Some(children) = node.get("files") {
            entries(children, &format!("{path}/"), output)?;
        } else if node.get("offset").is_some() {
            output.push(path);
        }
    }
    Ok(())
}

fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn lookup<'a>(header: &'a mut Value, path: &str) -> &'a mut Value {
    let mut node = &mut header["files"];
    for part in path.split('/') {
        node = if node.get(part).is_some() {
            &mut node[part]
        } else {
            &mut node["files"][part]
        };
    }

    node
}
fn frame_candidate(path: &str) -> bool {
    path.ends_with(".js")
        && (path.starts_with(".vite/build/main-")
            || path.starts_with(".vite/build/early-bootstrap-"))
}
fn patch(raw: &[u8], native_frames: bool) -> Result<Vec<u8>, String> {
    let (mut header, body_start) = parse_header(raw)?;
    let mut paths = Vec::new();
    entries(
        header.get("files").ok_or("Missing ASAR file tree")?,
        "",
        &mut paths,
    )?;
    let mut body = Vec::new();
    let mut bootstrap_count = 0;
    let mut frame_count = 0;
    for path in paths {
        let node = lookup(&mut header, &path);
        let original = read_data(raw, body_start, node)?;
        let mut data = original.to_vec();
        if path == ".vite/build/early-bootstrap.js" {
            bootstrap_count += 1;
            data.splice(0..0, BOOTSTRAP.iter().copied());
        }
        if native_frames && frame_candidate(&path) {
            if let Some(output) = native_window_frames(&data)? {
                frame_count += 1;
                data = output;
            }
        }
        append_entry(node, original, &data, &mut body)?;
    }
    if bootstrap_count != 1 {
        return Err("Expected exactly one supported bootstrap".into());
    }
    if native_frames && frame_count != 1 {
        return Err("Expected exactly one supported native window-frame implementation".into());
    }
    serialize(&header, &body)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args().skip(1);
    let path = arguments
        .next()
        .ok_or("Usage: lumen-asar-patch ARCHIVE [--native-frames]")?;
    let native_frames = match arguments.next().as_deref() {
        None => false,
        Some("--native-frames") => true,
        _ => return Err("Unsupported option".into()),
    };
    if arguments.next().is_some() {
        return Err("Too many options".into());
    }
    let raw = fs::read(&path)?;
    let output = patch(&raw, native_frames)?;
    fs::write(Path::new(&path), output)?;
    Ok(())
}
