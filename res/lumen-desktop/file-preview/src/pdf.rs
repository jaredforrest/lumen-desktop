use super::{
    Digest, MetadataExt, Path, PathBuf, PermissionsExt, Result, Sha256, Value, env, fs,
    json, limited, uri,
};
fn cache_directory() -> Result<PathBuf> {
    let base = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".cache"));
    let cache = base.join("lumen-desktop/previews");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    fs::set_permissions(&cache, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    Ok(cache)
}
pub(super) fn pdf(
    path: &Path,
    metadata: &fs::Metadata,
    page: u32,
    resolution: u32,
    result: &mut Value,
) -> Result<()> {
    let details = String::from_utf8_lossy(&limited(&[
        "pdfinfo",
        path.to_str().ok_or("Invalid path")?,
    ])?)
    .into_owned();
    let pages = details
        .lines()
        .find_map(|line| {
            line.strip_prefix("Pages:")
                .and_then(|value| value.trim().parse::<u32>().ok())
        })
        .unwrap_or(1)
        .max(1);
    let page = page.min(pages);
    let key = format!(
        "{}:{}:{}:{}:{}:{}:{}",
        path.display(),
        metadata.dev(),
        metadata.ino(),
        metadata.len(),
        metadata.mtime() * 1_000_000_000 + metadata.mtime_nsec(),
        page,
        resolution
    );
    let digest = Sha256::digest(key.as_bytes());
    let target = cache_directory()?.join(format!("{digest:x}.png"));
    if !target.exists() {
        render(path, &target, page, resolution)?;
    }
    result["type"] = json!("image");
    result["uri"] = json!(uri(&target));
    result["text"] = json!(format!("Page {page} of {pages}"));
    result["page"] = json!(page);
    result["pages"] = json!(pages);
    result["truncated"] = json!(false);
    Ok(())
}
fn render(path: &Path, target: &Path, page: u32, resolution: u32) -> Result<()> {
    let directory = target.parent().ok_or("Invalid preview cache")?;
    let temp = tempfile::Builder::new()
        .prefix("preview-")
        .tempdir_in(directory)
        .map_err(|e| e.to_string())?;
    let prefix = temp.path().join("page");
    limited(&[
        "pdftoppm",
        "-f",
        &page.to_string(),
        "-singlefile",
        "-scale-to",
        &resolution.to_string(),
        "-png",
        path.to_str().ok_or("Invalid path")?,
        prefix.to_str().ok_or("Invalid cache path")?,
    ])?;
    let rendered = prefix.with_extension("png");
    fs::set_permissions(&rendered, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    fs::rename(rendered, target).map_err(|e| e.to_string())?;
    prune(directory)
}
fn prune(directory: &Path) -> Result<()> {
    let mut files = fs::read_dir(directory)
        .map_err(|e| e.to_string())?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "png"))
        .filter_map(|path| {
            fs::metadata(&path)
                .ok()
                .and_then(|meta| meta.modified().ok())
                .map(|time| (time, path))
        })
        .collect::<Vec<_>>();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, old) in files.into_iter().skip(100) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}
