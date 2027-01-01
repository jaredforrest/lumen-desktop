use super::{LIMIT, MetadataExt, Path, PathBuf, Provider, Read, Result, fs, valid_text};

fn immutable(path: &Path, executable: bool) -> Result<PathBuf> {
    let p = fs::canonicalize(path).map_err(|_| "Configured sharing provider is unavailable")?;
    if !p.starts_with("/nix/store")
        || !p.is_file()
        || (executable && p.metadata().map_err(|_| "Unavailable provider")?.mode() & 0o111 == 0)
    {
        return Err("An immutable configured share provider is required".into());
    }
    Ok(p)
}
fn valid_id(s: &str) -> bool {
    s.len() <= 48
        && s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
pub(super) fn configured(manifest: Option<PathBuf>) -> Result<Vec<Provider>> {
    let Some(path) = manifest else {
        return Ok(vec![]);
    };
    let p = immutable(&path, false)?;
    let data = read_bounded(&p)?;
    let mut values: Vec<Provider> =
        serde_json::from_slice(&data).map_err(|_| "Invalid share provider configuration")?;
    if values.len() > 4 {
        return Err("At most four share providers are supported".into());
    }
    let mut ids = std::collections::HashSet::new();
    for v in &mut values {
        if !valid_id(&v.id)
            || !ids.insert(v.id.clone())
            || !valid_text(&v.label, 80)
            || !matches!(v.mode.as_str(), "protocol" | "nearby")
        {
            return Err("Invalid share provider configuration".into());
        }
        v.executable = immutable(&v.executable, true)?;
    }
    Ok(values)
}
fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    let mut data = vec![];
    fs::File::open(path)
        .map_err(|_| "Cannot read sharing configuration")?
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|_| "Cannot read sharing configuration")?;
    if data.len() > LIMIT {
        Err("Sharing configuration exceeds size limit".into())
    } else {
        Ok(data)
    }
}
