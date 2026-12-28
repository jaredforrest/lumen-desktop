use super::*;

struct Prepared {
    target: PathBuf,
    helper: PathBuf,
    original: String,
    modified: String,
}
fn prepare(shell: &Path, output: &Path, provider: &Provider) -> Result<Prepared> {
    let target = shell.join(provider.filename);
    if fs::symlink_metadata(&target)?.file_type().is_symlink()
        || !target.is_file()
        || !fs::canonicalize(&target)?.starts_with(&output)
    {
        return Err("Provider fixture target must be a private regular copy".into());
    }
    let original = fs::read_to_string(&target)?;
    if original.matches(provider.needle).count() != 1 {
        return Err(format!("Provider command seam changed: {}", provider.filename).into());
    }
    let helper = output.join(format!("{}-unavailable-provider", provider.kind));
    if helper.exists() || fs::symlink_metadata(&helper).is_ok() {
        return Err(format!("Provider helper already exists: {}", helper.display()).into());
    }
    let replacement = serde_json::to_string(&helper.to_string_lossy())?;
    let modified = original.replacen(provider.needle, &replacement, 1);
    if modified.replacen(&replacement, provider.needle, 1) != original {
        return Err("Provider seam roundtrip failed".into());
    }
    Ok(Prepared {
        target,
        helper,
        original,
        modified,
    })
}

pub(super) fn isolate(shell: &Path, output: &Path, executable: &Path) -> Result<Value> {
    let shell = fs::canonicalize(shell)?;
    let output = fs::canonicalize(output)?;
    if shell == output || !shell.starts_with(&output) {
        return Err("Provider fixtures require a private copied shell".into());
    }
    let mut prepared = Vec::new();
    for provider in &PROVIDERS {
        prepared.push(prepare(&shell, &output, provider)?);
    }
    let helper_hash = digest(&fs::read(executable)?);
    let mut records = Vec::new();
    for item in prepared {
        symlink(executable, &item.helper)?;
        fs::set_permissions(&item.target, fs::Permissions::from_mode(0o600))?;
        fs::write(&item.target, &item.modified)?;
        records.push(json!({
            "file":item.target,"originalSha256":digest(item.original.as_bytes()),
            "modifiedSha256":digest(item.modified.as_bytes()),"helper":item.helper,
            "helperSha256":helper_hash,"roundtrip":true,"originalMatchCount":1,
            "scope":"Only unrelated provider command target; non-status requests rejected"
        }));
    }
    let value = Value::Array(records);
    fs::write(
        output.join("provider-isolation.json"),
        format!("{}\n", serde_json::to_string_pretty(&value)?),
    )?;
    Ok(value)
}
