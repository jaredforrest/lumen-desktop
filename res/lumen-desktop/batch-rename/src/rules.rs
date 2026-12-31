use super::{Component, Path, PathBuf, Result, Value};
pub(super) fn normalize_path(value: &str) -> Result<PathBuf> {
    if !value.starts_with('/') || value.contains('\0') {
        return Err("A captured local selection is required".into());
    }
    let mut path = PathBuf::from("/");
    for component in Path::new(value).components() {
        match component {
            Component::RootDir | Component::CurDir => (),
            Component::ParentDir => {
                path.pop();
            }
            Component::Normal(name) => path.push(name),
            Component::Prefix(_) => return Err("A captured local selection is required".into()),
        }
    }
    if path == Path::new("/") {
        return Err("The filesystem root cannot be renamed".into());
    }
    Ok(path)
}
pub(super) fn identity(value: &Value) -> Result<(u64, u64)> {
    let data = value.as_object().ok_or("Invalid file identity")?;
    if data.len() != 2 || !data.contains_key("device") || !data.contains_key("inode") {
        return Err("Invalid file identity".into());
    }
    fn component(value: &Value) -> Result<u64> {
        if let Some(text) = value.as_str() {
            if text == "0"
                || (!text.starts_with('0')
                    && text.len() <= 20
                    && text.bytes().all(|byte| byte.is_ascii_digit()))
            {
                return text
                    .parse()
                    .map_err(|_| "Invalid or imprecise file identity".into());
            }
        }
        if let Some(integer) = value
            .as_u64()
            .filter(|number| *number <= 9_007_199_254_740_991)
        {
            return Ok(integer);
        }
        Err("Invalid or imprecise file identity".into())
    }
    Ok((component(&value["device"])?, component(&value["inode"])?))
}
pub(super) fn validate_name(value: &str, maximum: usize) -> Result<()> {
    if value.is_empty()
        || matches!(value, "." | "..")
        || value.contains('/')
        || value.chars().any(|ch| ch < ' ' || ch == '\u{7f}')
    {
        return Err("Names must not be empty or contain slashes or control characters".into());
    }
    if value.len() > maximum {
        return Err("The proposed name is too long for this folder".into());
    }
    Ok(())
}
pub(super) fn transform(name: &str, rule: &Value) -> Result<String> {
    let data = rule.as_object().ok_or("Invalid rename transformation")?;
    if data.len() != 3
        || !["mode", "first", "second"]
            .iter()
            .all(|key| data.contains_key(*key))
    {
        return Err("Invalid rename transformation".into());
    }
    let mode = rule["mode"]
        .as_str()
        .ok_or("Invalid rename transformation")?;
    let first = rule["first"]
        .as_str()
        .filter(|value| value.chars().count() <= 1024)
        .ok_or("Invalid rename transformation")?;
    let second = rule["second"]
        .as_str()
        .filter(|value| value.chars().count() <= 1024)
        .ok_or("Invalid rename transformation")?;
    match mode {
        "replace" if first.is_empty() => Err("Enter the text to replace".into()),
        "replace" => Ok(name.replace(first, second)),
        "prefix" | "suffix" if !second.is_empty() => {
            Err("Unexpected rename transformation text".into())
        }
        "prefix" => Ok(format!("{first}{name}")),
        "suffix" => Ok(format!("{name}{first}")),
        _ => Err("Invalid rename transformation".into()),
    }
}
