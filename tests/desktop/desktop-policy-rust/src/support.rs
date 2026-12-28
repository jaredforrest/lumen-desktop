use super::*;
pub(super) fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
pub(super) fn need(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
pub(super) fn path(value: &Path) -> String {
    value.to_string_lossy().into_owned()
}
pub(super) fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
pub(super) fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
pub(super) fn load(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
pub(super) fn hash(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}
pub(super) fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        };
        if Instant::now() >= deadline {
            return Err(fail(format!(
                "Desktop policy timeout waiting for {label}: {last}"
            )));
        }
        pause(40)
    }
}
pub(super) fn first(root: &Path, prefix: &str, suffix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .find(|p| {
            p.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with(prefix) && !name.ends_with(suffix)
            })
        }))
}
pub(super) fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        let kind = fs::symlink_metadata(&from)?.file_type();
        if kind.is_symlink() {
            symlink(fs::read_link(&from)?, &to)?
        } else if kind.is_dir() {
            copy_tree(&from, &to)?
        } else if kind.is_file() {
            fs::copy(&from, &to)?;
            let mut permissions = fs::metadata(&to)?.permissions();
            permissions.set_mode(permissions.mode() | 0o200);
            fs::set_permissions(&to, permissions)?
        } else {
            return Err(fail(format!("Unsupported asset {}", from.display())));
        }
    }
    Ok(())
}
pub(super) fn launcher_env(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let result = Command::new(launcher).arg("--print-env0").output()?;
    need(result.status.success(), "Launcher environment unavailable")?;
    let mut vars = BTreeMap::new();
    for bytes in result.stdout.split(|byte| *byte == 0) {
        if let Some((key, value)) = std::str::from_utf8(bytes)?.split_once('=') {
            vars.insert(key.into(), value.into());
        }
    }
    Ok(vars)
}
pub(super) fn nodes<'a>(root: &'a Value, all: &mut Vec<&'a Value>) {
    all.push(root);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = root[key].as_array() {
            for child in children {
                nodes(child, all)
            }
        }
    }
}
pub(super) fn find_node(tree: &Value, predicate: impl Fn(&Value) -> bool) -> Option<Value> {
    let mut all = Vec::new();
    nodes(tree, &mut all);
    all.into_iter().find(|node| predicate(node)).cloned()
}
pub(super) fn members(tree: &Value, predicate: impl Fn(&Value) -> bool) -> Vec<Value> {
    let mut all = Vec::new();
    nodes(tree, &mut all);
    all.into_iter()
        .filter(|node| predicate(node))
        .cloned()
        .collect()
}
pub(super) fn number(value: &Value) -> Result<i64> {
    value
        .as_i64()
        .ok_or_else(|| fail(format!("Expected integer: {value}")))
}
