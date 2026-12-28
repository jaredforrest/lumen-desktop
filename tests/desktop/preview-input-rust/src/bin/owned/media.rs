use super::*;

pub(super) fn image(path: &Path, width: i64, height: i64, rgb: [u8; 3]) -> Result<()> {
    Raster {
        width,
        height,
        pixels: rgb.repeat((width * height) as usize),
    }
    .save(path)
}
pub(super) fn video(f: &Session, path: &Path, color: &str, duration: u32) -> Result<()> {
    f.call(
        "ffmpeg",
        &[
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            &format!("color=c={color}:s=320x240:r=10"),
            "-t",
            &duration.to_string(),
            "-an",
            "-c:v",
            "ffv1",
            &s(path),
        ],
    )?;
    Ok(())
}
pub(super) fn uri_path(uri: &str) -> PathBuf {
    PathBuf::from(uri.strip_prefix("file://").unwrap_or(uri))
}
pub(super) fn uri(path: &Path) -> String {
    format!("file://{}", s(path).replace(' ', "%20"))
}
pub(super) fn stat_start(pid: u32) -> Result<String> {
    Ok(fs::read_to_string(format!("/proc/{pid}/stat"))?
        .rsplit_once(") ")
        .ok_or("stat")?
        .1
        .split_whitespace()
        .nth(19)
        .ok_or("start")?
        .to_owned())
}
pub(super) fn find_node(tree: &Value, title: &str) -> Option<Value> {
    if tree["name"] == title && tree["app_id"] == "org.quickshell" {
        return Some(tree.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in tree[key].as_array().into_iter().flatten() {
            if let Some(n) = find_node(child, title) {
                return Some(n);
            }
        }
    }
    None
}
