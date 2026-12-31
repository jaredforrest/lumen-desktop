use super::{
    File, ImageFormat, ImageReader, MetadataExt, OpenOptions, OpenOptionsExt, Read, Result,
    Seek, SeekFrom, Value, Write, fs, json, key_for, runtime,
};
pub(super) fn image_info(path: &str) -> Result<Value> {
    if !path.starts_with('/') || path.contains(['\n', '\r', '\0']) {
        return Err("Choose an absolute local PNG or JPEG file.".into());
    }
    let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
    let signature = json!([
        metadata.dev(),
        metadata.ino(),
        metadata.len(),
        metadata.mtime_nsec() as i128 + metadata.mtime() as i128 * 1_000_000_000,
        metadata.ctime_nsec() as i128 + metadata.ctime() as i128 * 1_000_000_000
    ]);
    let directory = runtime()?.join("wallpaper-metadata");
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let cache = directory.join(format!("{}.json", key_for(path)));
    if let Ok(saved) = fs::read(&cache)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .ok_or(())
    {
        if saved["signature"] == signature && saved["metadata"].is_object() {
            return Ok(saved["metadata"].clone());
        }
    }
    let result = decode(path)?;
    let pending = directory.join(format!("{}.{}.new", key_for(path), std::process::id()));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&pending)
        .map_err(|e| e.to_string())?;
    file.write_all(
        json!({"signature":signature,"metadata":result})
            .to_string()
            .as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    fs::rename(pending, cache).map_err(|e| e.to_string())?;
    Ok(result)
}

fn decode(path: &str) -> Result<Value> {
    let reader = ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let format = match reader.format() {
        Some(ImageFormat::Png) => "PNG",
        Some(ImageFormat::Jpeg) => "JPEG",
        _ => return Err("Only still PNG and JPEG images are supported.".into()),
    };
    if format == "PNG" && animated_png(path)? {
        return Err("Only still PNG and JPEG images are supported.".into());
    }
    let (width, height) = image::image_dimensions(path).map_err(|e| e.to_string())?;
    if u64::from(width) * u64::from(height) > 64_000_000 {
        return Err("Image exceeds the 64 million pixel limit.".into());
    }
    let decoded = reader.decode().map_err(|e| e.to_string())?;
    if decoded.width() != width || decoded.height() != height {
        return Err("Image dimensions changed".into());
    }
    let result = json!({"width":width,"height":height,"format":format});
    Ok(result)
}
fn animated_png(path: &str) -> Result<bool> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut signature = [0u8; 8];
    file.read_exact(&mut signature).map_err(|e| e.to_string())?;
    if signature != [137, 80, 78, 71, 13, 10, 26, 10] {
        return Err("Invalid PNG signature".into());
    }
    loop {
        let mut header = [0u8; 8];
        file.read_exact(&mut header).map_err(|e| e.to_string())?;
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as i64;
        match &header[4..] {
            b"acTL" => return Ok(true),
            b"IDAT" | b"IEND" => return Ok(false),
            _ => {
                file.seek(SeekFrom::Current(length + 4))
                    .map_err(|e| e.to_string())?;
            }
        }
    }
}
