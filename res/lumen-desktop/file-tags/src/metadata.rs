use super::{ATTRIBUTE, AsRawFd, File, IDS, MAX_RAW, Path, Result, TAGS, Value, cpath, json};
pub(super) fn missing(code: i32) -> bool {
    code == libc::ENODATA
}
pub(super) fn unsupported(code: i32) -> bool {
    code == libc::ENOTSUP || code == libc::EOPNOTSUPP
}

pub(super) fn read_raw_path(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    let path = cpath(path).map_err(std::io::Error::other)?;
    let attribute = ATTRIBUTE;
    let mut raw = vec![0_u8; MAX_RAW + 1];
    // SAFETY: Both C strings outlive the call and raw has raw.len() writable bytes.
    let length = unsafe {
        libc::lgetxattr(
            path.as_ptr(),
            attribute.as_ptr(),
            raw.as_mut_ptr().cast(),
            raw.len(),
        )
    };
    finish_read(raw, length)
}

pub(super) fn read_raw_fd(file: &File) -> std::io::Result<Option<Vec<u8>>> {
    let attribute = ATTRIBUTE;
    let mut raw = vec![0_u8; MAX_RAW + 1];
    // SAFETY: File owns the fd, ATTRIBUTE is terminated and the output length matches raw.
    let length = unsafe {
        libc::fgetxattr(
            file.as_raw_fd(),
            attribute.as_ptr(),
            raw.as_mut_ptr().cast(),
            raw.len(),
        )
    };
    finish_read(raw, length)
}

fn finish_read(mut raw: Vec<u8>, length: isize) -> std::io::Result<Option<Vec<u8>>> {
    if length < 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error().is_some_and(missing) {
            return Ok(None);
        }
        return Err(error);
    }
    raw.truncate(length as usize);
    Ok(Some(raw))
}

pub(super) fn validate(value: &Value) -> Result<Vec<String>> {
    let ids = value
        .as_array()
        .ok_or("Choose distinct supported colour tags")?;
    let mut result = Vec::new();
    for value in ids {
        let id = value
            .as_str()
            .filter(|id| IDS.contains(id))
            .ok_or("Choose distinct supported colour tags")?;
        if result.iter().any(|existing| existing == id) {
            return Err("Choose distinct supported colour tags".into());
        }
        result.push(id.to_owned());
    }
    Ok(result)
}

pub(super) fn decode(raw: &[u8]) -> Result<Vec<String>> {
    if raw.len() > MAX_RAW {
        return Err("Tag metadata exceeds its size limit".into());
    }
    let value: Value = serde_json::from_slice(raw).map_err(|error| error.to_string())?;
    if !value.is_object() || value["version"].as_u64() != Some(1) {
        return Err("Unsupported tag metadata version".into());
    }
    validate(&value["tags"])
}

pub(super) fn projection(raw: std::io::Result<Option<Vec<u8>>>) -> Value {
    let ids = match raw {
        Ok(None) => return json!({"tags":[],"supported":true,"error":""}),
        Ok(Some(raw)) => match decode(&raw) {
            Ok(ids) => ids,
            Err(error) => {
                return json!({"tags":[],"supported":true,
                "error":format!("Colour tag metadata could not be read: {error}")});
            }
        },
        Err(error) if error.raw_os_error() == Some(libc::ERANGE) => {
            return json!({"tags":[],"supported":true,
            "error":"Colour tag metadata could not be read: Tag metadata exceeds its size limit"});
        }
        Err(error) => {
            return json!({"tags":[],"supported":false,
            "error":format!("This item cannot store colour tags: {error}")});
        }
    };
    json!({"tags":TAGS.iter().filter(|(id,_,_)| ids.iter().any(|value| value == id))
        .map(|(id,label,color)| json!({"id":id,"label":label,"color":color})).collect::<Vec<_>>(),
        "supported":true,"error":""})
}
