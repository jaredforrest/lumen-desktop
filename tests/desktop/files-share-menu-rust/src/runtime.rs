use super::*;

pub fn immutable(path: &Path) -> Result<PathBuf> {
    let value = fs::canonicalize(path)?;
    require(
        value.starts_with("/nix/store") && value.is_file(),
        "Existing immutable fixture dependency required",
    )?;
    Ok(value)
}
pub fn digest(data: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(data))
}
pub(super) fn file_hash(path: &Path) -> Result<String> {
    Ok(digest(fs::read(path)?))
}
fn tree_hashes(root: &Path, folder: &Path, hashes: &mut BTreeMap<String, String>) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            tree_hashes(root, &path, hashes)?;
        } else if path.is_file() {
            hashes.insert(
                path.strip_prefix(root)?.to_string_lossy().into_owned(),
                file_hash(&path)?,
            );
        }
    }
    Ok(())
}
pub(super) fn tree_hash(root: &Path) -> Result<String> {
    let mut hashes = BTreeMap::new();
    tree_hashes(root, root, &mut hashes)?;
    Ok(digest(serde_json::to_vec(&hashes)?))
}
pub fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
pub fn launcher_environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher).arg("--print-env0").output()?;
    require(
        output.status.success(),
        "Installed launcher environment failed",
    )?;
    let mut values = BTreeMap::new();
    for row in output
        .stdout
        .split(|b| *b == 0)
        .filter(|row| !row.is_empty())
    {
        if let Some((key, value)) = std::str::from_utf8(row)?.split_once('=') {
            values.insert(key.into(), value.into());
        }
    }
    Ok(values)
}
pub(super) fn find_program(name: &str) -> Result<PathBuf> {
    for folder in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let path = folder.join(name);
        if path.is_file() {
            return Ok(path);
        }
    }
    Err(fail(format!("{name} not found in pinned PATH")))
}
pub(super) fn command_args(options: &Options, inside: bool, run: bool) -> Vec<String> {
    let mut args = vec![
        "--launcher".into(),
        options.launcher.display().to_string(),
        "--fontconfig".into(),
        options.fontconfig.display().to_string(),
        "--output".into(),
        options.output.display().to_string(),
    ];
    if let Some(path) = &options.window_source {
        args.push("--window-source".into());
        args.push(path.display().to_string());
    }
    if inside {
        args.push("--inside".into());
    }
    if run {
        args.push("--run".into());
    }
    args
}

pub fn replace_once(
    path: &Path,
    old: &str,
    new: &str,
    reason: &str,
    seams: &mut Vec<Value>,
) -> Result<()> {
    let before = fs::read_to_string(path)?;
    require(
        before.matches(old).count() == 1,
        &format!("Expected one seam: {}", path.display()),
    )?;
    let after = before.replacen(old, new, 1);
    require(
        after.replacen(new, old, 1) == before,
        "Fixture seam was not reversible",
    )?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    fs::write(path, &after)?;
    seams.push(json!({"path":path,"reason":reason,"beforeSha256":digest(before.as_bytes()),
                "afterSha256":digest(after.as_bytes()),"old":old,"new":new}));
    Ok(())
}
