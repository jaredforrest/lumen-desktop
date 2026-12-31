use super::{DbusValue, HashMap, OpenOptions, OpenOptionsExt, OwnedValue, Structure};
pub(super) fn inline_image(
    hints: &HashMap<String, OwnedValue>,
    directory: &std::path::Path,
    id: u32,
) -> Option<String> {
    let raw = hints
        .get("image-data")
        .or_else(|| hints.get("image_data"))
        .or_else(|| hints.get("icon_data"))?;
    let structure = Structure::try_from(raw.try_clone().ok()?).ok()?;
    let fields = structure.fields();
    if fields.len() != 7 {
        return None;
    }
    let (width, height, stride, alpha, channels) = dimensions(fields)?;
    let packed = pack(fields, width, height, stride, channels)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let path = directory.join(format!("image-{id}-{stamp}.png"));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .ok()?;
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(if alpha {
        png::ColorType::Rgba
    } else {
        png::ColorType::Rgb
    });
    encoder.set_depth(png::BitDepth::Eight);
    let result = encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&packed));
    if result.is_err() {
        let _ = std::fs::remove_file(path);
        return None;
    }
    lumen_notifications::local_image(path.to_str()?).into()
}
fn dimensions(fields: &[DbusValue]) -> Option<(i32, i32, i32, bool, i32)> {
    let width = i32::try_from(&fields[0]).ok()?;
    let height = i32::try_from(&fields[1]).ok()?;
    let stride = i32::try_from(&fields[2]).ok()?;
    let alpha = bool::try_from(&fields[3]).ok()?;
    let bits = i32::try_from(&fields[4]).ok()?;
    let channels = i32::try_from(&fields[5]).ok()?;
    if !(1..=2048).contains(&width)
        || !(1..=2048).contains(&height)
        || bits != 8
        || channels != if alpha { 4 } else { 3 }
        || stride < width * channels
        || stride > 16384
    {
        return None;
    }
    Some((width, height, stride, alpha, channels))
}
fn pack(
    fields: &[DbusValue],
    width: i32,
    height: i32,
    stride: i32,
    channels: i32,
) -> Option<Vec<u8>> {
    let DbusValue::Array(array) = &fields[6] else {
        return None;
    };
    let bytes = array
        .inner()
        .iter()
        .map(u8::try_from)
        .collect::<std::result::Result<Vec<_>, _>>()
        .ok()?;
    let required = (stride as usize)
        .checked_mul(height as usize - 1)?
        .checked_add(width as usize * channels as usize)?;
    if bytes.len() < required || bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    let mut packed = Vec::with_capacity(width as usize * height as usize * channels as usize);
    for line in 0..height as usize {
        let begin = line * stride as usize;
        let end = begin + width as usize * channels as usize;
        packed.extend_from_slice(bytes.get(begin..end)?);
    }
    Some(packed)
}
