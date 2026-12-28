use super::*;

pub(super) fn node(tree: &Value, pid: u32, title: &str) -> Option<Value> {
    if tree["pid"].as_u64() == Some(pid as u64)
        && tree["name"] == title
        && tree["app_id"] == "org.quickshell"
    {
        return Some(tree.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in tree[key].as_array().into_iter().flatten() {
            if let Some(n) = node(child, pid, title) {
                return Some(n);
            }
        }
    }
    None
}
pub(super) fn patch(path: &Path, marker: &str, addition: &str) -> Result<(String, String)> {
    let original = fs::read_to_string(path)?;
    ensure(
        original.matches(marker).count() == 1,
        format!("Unique markup instrumentation marker: {marker}"),
    )?;
    let modified = original.replacen(marker, addition, 1);
    ensure(
        modified.replacen(addition, marker, 1) == original,
        "Markup instrumentation roundtrip",
    )?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    fs::write(path, &modified)?;
    Ok((
        sha_bytes(original.as_bytes()),
        sha_bytes(modified.as_bytes()),
    ))
}
fn exif(orientation: u16) -> Vec<u8> {
    let mut v = b"Exif\0\0II".to_vec();
    v.extend(42_u16.to_le_bytes());
    v.extend(8_u32.to_le_bytes());
    v.extend(1_u16.to_le_bytes());
    v.extend(0x0112_u16.to_le_bytes());
    v.extend(3_u16.to_le_bytes());
    v.extend(1_u32.to_le_bytes());
    v.extend(orientation.to_le_bytes());
    v.extend(0_u16.to_le_bytes());
    v.extend(0_u32.to_le_bytes());
    v
}
fn orient_jpeg(path: &Path, orientation: u16) -> Result<()> {
    let bytes = fs::read(path)?;
    ensure(bytes.starts_with(&[0xff, 0xd8]), "JPEG signature")?;
    let payload = exif(orientation);
    let mut result = vec![0xff, 0xd8, 0xff, 0xe1];
    result.extend(((payload.len() + 2) as u16).to_be_bytes());
    result.extend(payload);
    result.extend(&bytes[2..]);
    fs::write(path, result)?;
    Ok(())
}
fn orient_webp(path: &Path, orientation: u16) -> Result<()> {
    let bytes = fs::read(path)?;
    ensure(
        bytes.len() > 20 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "WebP signature",
    )?;
    let mut result = b"RIFF\0\0\0\0WEBPVP8X".to_vec();
    result.extend(10_u32.to_le_bytes());
    result.extend([0x08, 0, 0, 0, 79, 0, 0, 39, 0, 0]);
    result.extend(&bytes[12..]);
    result.extend(b"EXIF");
    let payload = exif(orientation);
    result.extend((payload.len() as u32).to_le_bytes());
    result.extend(payload);
    if result.len() % 2 != 0 {
        result.push(0)
    }
    let len = (result.len() - 8) as u32;
    result[4..8].copy_from_slice(&len.to_le_bytes());
    fs::write(path, result)?;
    Ok(())
}
pub(super) fn oriented(t: &Test, extension: &str, orientation: u16) -> Result<PathBuf> {
    let root = t.f.root.path();
    let raw = root.join("quadrants.png");
    let mut pixels = vec![0; 80 * 40 * 3];
    for y in 0..40 {
        for x in 0..80 {
            let rgb = match (x < 40, y < 20) {
                (true, true) => [255, 0, 0],
                (false, true) => [0, 255, 0],
                (true, false) => [0, 0, 255],
                (false, false) => [255, 255, 0],
            };
            pixels[(y * 80 + x) * 3..(y * 80 + x) * 3 + 3].copy_from_slice(&rgb)
        }
    }
    Raster {
        width: 80,
        height: 40,
        pixels,
    }
    .save(&raw)?;
    let target = root.join(format!("oriented.{extension}"));
    let format = if extension == "jpg" { "JPEG" } else { "WEBP" };
    t.f.call(
        "magick",
        &[
            &s(&raw),
            "-define",
            "webp:lossless=true",
            "-quality",
            "95",
            &format!("{format}:{}", s(&target)),
        ],
    )?;
    if extension == "jpg" {
        orient_jpeg(&target, orientation)?
    } else {
        orient_webp(&target, orientation)?
    };
    Ok(target)
}
pub(super) fn close_colour(actual: [u8; 3], expected: [u8; 3]) -> bool {
    actual
        .into_iter()
        .zip(expected)
        .all(|(a, b)| a.abs_diff(b) < 24)
}
