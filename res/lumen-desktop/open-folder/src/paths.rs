use super::{Component, OsStr, Path, PathBuf, env};
fn decode_file_url(value: &str) -> Result<PathBuf, String> {
    let mut part = &value[5..];
    if let Some(without_slashes) = part.strip_prefix("//") {
        let (host, path) = without_slashes
            .split_once('/')
            .unwrap_or((without_slashes, ""));
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            return Err("remote file URLs are not supported".into());
        }
        part = if path.is_empty() {
            ""
        } else {
            &without_slashes[host.len()..]
        };
    }
    if part.contains(['?', '#']) {
        return Err("file URLs must escape query and fragment characters".into());
    }
    decode_path(part)
}
fn decode_path(part: &str) -> Result<PathBuf, String> {
    let mut bytes = Vec::with_capacity(part.len());
    let source = part.as_bytes();
    let mut index = 0;
    while index < source.len() {
        if source[index] == b'%' {
            if index + 2 >= source.len() {
                return Err("invalid percent escape in file URL".into());
            }
            let digit = |byte: u8| -> Option<u8> {
                match byte {
                    b'0'..=b'9' => Some(byte - b'0'),
                    b'a'..=b'f' => Some(byte - b'a' + 10),
                    b'A'..=b'F' => Some(byte - b'A' + 10),
                    _ => None,
                }
            };
            let high = digit(source[index + 1]).ok_or("invalid percent escape in file URL")?;
            let low = digit(source[index + 2]).ok_or("invalid percent escape in file URL")?;
            bytes.push(high * 16 + low);
            index += 3;
        } else {
            bytes.push(source[index]);
            index += 1;
        }
    }
    let decoded = String::from_utf8(bytes).map_err(|_| "invalid UTF-8 in file URL")?;
    if decoded.contains('\0') || !Path::new(&decoded).is_absolute() {
        return Err("file URL must contain an absolute path".into());
    }
    Ok(PathBuf::from(decoded))
}

fn absolute_lexical(path: &Path) -> Result<PathBuf, String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir()
            .map_err(|error| error.to_string())?
            .join(path)
    };
    let mut result = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::RootDir => result.push("/"),
            Component::CurDir => (),
            Component::ParentDir => {
                result.pop();
            }
            Component::Normal(value) => result.push(value),
            Component::Prefix(_) => unreachable!("Unix paths have no prefix"),
        }
    }
    Ok(result)
}

fn has_scheme(text: &str) -> bool {
    text.find(':').is_some_and(|position| {
        position > 0
            && text[..position]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}
pub(super) fn directory_path(value: &OsStr) -> Result<PathBuf, String> {
    if value.is_empty() {
        return Err("empty or invalid folder argument".into());
    }
    let path = if value
        .to_str()
        .is_some_and(|text| text.to_ascii_lowercase().starts_with("file:"))
    {
        decode_file_url(value.to_str().expect("checked above"))?
    } else {
        let path = PathBuf::from(value);
        if !path.is_dir() && value.to_str().is_some_and(has_scheme) {
            return Err("only local folders and file URLs are supported".into());
        }
        path
    };
    if !path.is_dir() {
        return Err("folder does not exist or is not a directory".into());
    }
    absolute_lexical(&path)
}

#[cfg(test)]
mod tests {
    use super::decode_file_url;
    #[test]
    fn rejects_nonlocal_and_malformed_urls() {
        assert!(decode_file_url("file://server/tmp").is_err());
        assert!(decode_file_url("file:///tmp/%ZZ").is_err());
        assert!(decode_file_url("file:///tmp/%00").is_err());
        assert!(decode_file_url("file:relative").is_err());
        assert!(decode_file_url("file:///tmp/x#fragment").is_err());
    }

    #[test]
    fn decodes_local_urls_once() {
        assert_eq!(
            decode_file_url("file://localhost/tmp/a%20b")
                .unwrap()
                .to_str(),
            Some("/tmp/a b")
        );
        assert_eq!(
            decode_file_url("file:///tmp/%2520").unwrap().to_str(),
            Some("/tmp/%20")
        );
    }
}
