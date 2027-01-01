use super::{
    Command, Digest, FileTypeExt, HashSet, MAX_FRAME, MetadataExt, Path, PathBuf, Result, Sha256,
    Value, fs,
};
fn epoch(path: &Path) -> Result<String> {
    let info = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
    if !info.file_type().is_socket() || info.uid() != unsafe { libc::getuid() } {
        return Err("Compositor endpoint is not an owned socket".into());
    }
    let raw = format!(
        "{}:{}:{}",
        info.dev(),
        info.ino(),
        info.ctime() as i128 * 1_000_000_000 + info.ctime_nsec() as i128
    );
    Ok(format!("{:x}", Sha256::digest(raw.as_bytes()))[..24].to_owned())
}
pub(super) fn window_nodes(tree: &Value) -> Result<Vec<Value>> {
    let mut pending = vec![tree];
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    while let Some(node) = pending.pop() {
        if seen.len() > 100000 {
            return Err("Compositor tree exceeds the supported limit".into());
        }
        let object = node.as_object().ok_or("Invalid compositor tree")?;
        if let Some(ident) = object.get("id").filter(|id| !id.is_null()) {
            let id = ident.as_i64().ok_or("Invalid compositor identity")?;
            if !seen.insert(id) {
                return Err("Invalid compositor identity".into());
            }
        }
        for key in ["nodes", "floating_nodes"] {
            if let Some(children) = object.get(key) {
                let children = children.as_array().ok_or("Invalid compositor children")?;
                pending.extend(children);
            }
        }
        if !node["app_id"].is_null() || !node["window"].is_null() {
            result.push(node.clone());
        }
    }
    Ok(result)
}
pub(super) fn tree() -> Result<(String, Vec<Value>)> {
    let path =
        PathBuf::from(std::env::var_os("SWAYSOCK").ok_or("No supported compositor session")?);
    let first = epoch(&path)?;
    let output = Command::new("timeout")
        .args(["5", "swaymsg", "-r", "-t", "get_tree"])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() || output.stdout.is_empty() || output.stdout.len() > MAX_FRAME {
        return Err("Unable to read compositor tree".into());
    }
    let value: Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "Invalid compositor tree")?;
    if epoch(&path)? != first {
        return Err("Compositor changed; select the application again".into());
    }
    Ok((first, window_nodes(&value)?))
}
pub(super) fn application_id(node: &Value) -> Option<&str> {
    node["app_id"]
        .as_str()
        .or_else(|| node["window_properties"]["class"].as_str())
}
pub(super) fn verified_window_pid(node: &Value) -> Result<u64> {
    let pid = node["pid"]
        .as_u64()
        .filter(|pid| *pid >= 2)
        .ok_or("Application process identity is unavailable")?;
    match node["shell"].as_str() {
        Some("xdg_shell") => Ok(pid),
        Some("xwayland") => {
            let window = node["window"]
                .as_u64()
                .and_then(|id| u32::try_from(id).ok())
                .filter(|id| *id > 0)
                .ok_or("Invalid X11 window")?;
            let child = Command::new("timeout")
                .arg("5s")
                .arg(std::env::current_exe().map_err(|error| error.to_string())?)
                .args(["--x11-peer", &window.to_string()])
                .output()
                .map_err(|error| error.to_string())?;
            let trusted = String::from_utf8_lossy(&child.stdout)
                .trim()
                .parse::<u64>()
                .ok();
            if !child.status.success() || trusted != Some(pid) {
                return Err("The X server could not verify the selected application's process; nothing was terminated"
                        .into());
            }
            Ok(pid)
        }
        _ => Err("The selected window has no supported process identity".into()),
    }
}
