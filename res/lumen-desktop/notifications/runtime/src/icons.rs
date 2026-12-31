use super::Path;
pub(super) fn encode_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = "file://".to_owned();
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            uri.push(*byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}
fn decode_percent(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut result = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let code = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            result.push(u8::from_str_radix(code, 16).ok()?);
            i += 3;
        } else {
            result.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(result).ok()
}
pub fn local_image(value: &str) -> String {
    let decoded = if let Some(rest) = value.strip_prefix("file://") {
        let slash = rest.find('/').unwrap_or(rest.len());
        if !["", "localhost"].contains(&&rest[..slash]) {
            return String::new();
        }
        match decode_percent(&rest[slash..]) {
            Some(path) => path,
            None => return String::new(),
        }
    } else {
        value.to_owned()
    };
    let path = Path::new(&decoded);
    if path.is_absolute() && path.is_file() {
        encode_uri(path)
    } else {
        String::new()
    }
}
pub fn themed_icon(value: &str) -> String {
    let local = local_image(value);
    if !local.is_empty() {
        return local;
    }
    if !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || "_.+-".contains(c))
    {
        value.to_owned()
    } else {
        String::new()
    }
}
