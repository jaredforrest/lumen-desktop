use super::{File, MetadataExt, OsStringExt, PathBuf, RawValue, Result, fs};
// JSON filenames use surrogate escapes for undecodable Unix bytes. Preserve their
// literal JSON and filesystem identity; never coerce through a lossy UTF-8 string.
fn path_bytes(raw: &RawValue) -> Result<Vec<u8>> {
    let s = raw.get();
    if !s.starts_with('"') || !s.ends_with('"') {
        return Err("Invalid captured file path".into());
    }
    let mut chars = s[1..s.len() - 1].chars();
    let mut bytes = vec![];
    while let Some(c) = chars.next() {
        if c != '\\' {
            let mut b = [0; 4];
            bytes.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
            continue;
        }
        let c = chars.next().ok_or("Invalid filename escape")?;
        match c {
            '"' | '\\' | '/' => bytes.push(c as u8),
            'b' => bytes.push(8),
            'f' => bytes.push(12),
            'n' => bytes.push(10),
            'r' => bytes.push(13),
            't' => bytes.push(9),
            'u' => unicode_escape(&mut chars, &mut bytes)?,
            _ => return Err("Invalid filename escape".into()),
        }
    }
    Ok(bytes)
}

fn unicode_escape(chars: &mut std::str::Chars<'_>, bytes: &mut Vec<u8>) -> Result<()> {
    let mut digits = String::new();
    for _ in 0..4 {
        digits.push(chars.next().ok_or("Invalid filename escape")?)
    }
    let first = u16::from_str_radix(&digits, 16).map_err(|_| "Invalid filename escape")?;
    if (0xdc80..=0xdcff).contains(&first) {
        bytes.push((first - 0xdc00) as u8)
    } else {
        let value = decode_surrogate(chars, first)?;
        let ch = char::from_u32(value).ok_or("Invalid filename surrogate")?;
        let mut b = [0; 4];
        bytes.extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
    }

    Ok(())
}
fn decode_surrogate(chars: &mut std::str::Chars<'_>, first: u16) -> Result<u32> {
    let value = if (0xd800..=0xdbff).contains(&first) {
        if chars.next() != Some('\\') || chars.next() != Some('u') {
            return Err("Invalid filename surrogate".into());
        }
        let mut digits = String::new();
        for _ in 0..4 {
            digits.push(chars.next().ok_or("Invalid filename surrogate")?)
        }
        let second = u16::from_str_radix(&digits, 16).map_err(|_| "Invalid filename surrogate")?;
        if !(0xdc00..=0xdfff).contains(&second) {
            return Err("Invalid filename surrogate".into());
        }
        0x10000 + (((first as u32 - 0xd800) << 10) | (second as u32 - 0xdc00))
    } else {
        first as u32
    };
    Ok(value)
}
pub(super) fn selection(files: &[File]) -> Result<Vec<PathBuf>> {
    if !(1..=128).contains(&files.len()) {
        return Err("Select between one and 128 regular files".into());
    }
    let mut paths = vec![];
    for row in files {
        let bytes = path_bytes(&row.path)?;
        if bytes.first() != Some(&b'/') || bytes.contains(&0) || bytes.len() > 4096 {
            return Err("Invalid captured file path".into());
        }
        let path = PathBuf::from(std::ffi::OsString::from_vec(bytes));
        if paths.contains(&path) {
            return Err("Duplicate captured file path".into());
        }
        for s in [&row.device, &row.inode] {
            if s.parse::<u64>().map(|n| n.to_string()).as_ref() != Ok(s) {
                return Err("Invalid captured file identity".into());
            }
        }
        let info = fs::symlink_metadata(&path)
            .map_err(|_| "Selected files changed. Select them and open Share again.")?;
        if !info.is_file()
            || info.dev().to_string() != row.device
            || info.ino().to_string() != row.inode
        {
            return Err("Selected files changed. Select them and open Share again.".into());
        }
        paths.push(path);
    }
    Ok(paths)
}
