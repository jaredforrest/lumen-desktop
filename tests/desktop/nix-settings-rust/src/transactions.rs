use super::*;

pub(super) fn invoke(
    runtime: &Path,
    root: &Path,
    source: &Path,
    builder: &Path,
    args: &[&str],
) -> Result<Value> {
    let output = Command::new(runtime)
        .args(args)
        .env("XDG_RUNTIME_DIR", root.join("runtime"))
        .env("LUMEN_NIX_SETTINGS_SOURCE", source)
        .env("LUMEN_NIX_SETTINGS_BUILDER", builder)
        .env_remove("LUMEN_NIX_SETTINGS_ACTIVE")
        .env_remove("LUMEN_NIX_SETTINGS_DEPLOY")
        .env_remove("LUMEN_NIX_SETTINGS_BUILD_SOURCE")
        .output()?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    require(
        output.status.success(),
        &format!(
            "Settings command {args:?} failed: {value} / {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(value)
}

pub(super) fn reject(
    runtime: &Path,
    root: &Path,
    source: &Path,
    builder: &Path,
    value: &str,
) -> Result<()> {
    let before = fs::read(source)?;
    let output = Command::new(runtime)
        .args(["patch", "windows", value])
        .env("XDG_RUNTIME_DIR", root.join("runtime"))
        .env("LUMEN_NIX_SETTINGS_SOURCE", source)
        .env("LUMEN_NIX_SETTINGS_BUILDER", builder)
        .env_remove("LUMEN_NIX_SETTINGS_ACTIVE")
        .env_remove("LUMEN_NIX_SETTINGS_DEPLOY")
        .env_remove("LUMEN_NIX_SETTINGS_BUILD_SOURCE")
        .output()?;
    require(
        !output.status.success(),
        "Invalid owned geometry value was accepted",
    )?;
    require(
        fs::read(source)? == before,
        "Rejected value changed authoritative source",
    )
}
pub(super) fn reject_shortcut(
    Settings {
        runtime,
        root,
        source,
        builder,
    }: Settings<'_>,
    expected: &Value,
    value: &Value,
) -> Result<()> {
    let before = fs::read(source)?;
    let output = Command::new(runtime)
        .args([
            "compare-set",
            "shortcuts",
            &expected.to_string(),
            &value.to_string(),
        ])
        .env("XDG_RUNTIME_DIR", root.join("runtime"))
        .env("LUMEN_NIX_SETTINGS_SOURCE", source)
        .env("LUMEN_NIX_SETTINGS_BUILDER", builder)
        .env_remove("LUMEN_NIX_SETTINGS_ACTIVE")
        .env_remove("LUMEN_NIX_SETTINGS_DEPLOY")
        .env_remove("LUMEN_NIX_SETTINGS_BUILD_SOURCE")
        .output()?;
    require(
        !output.status.success(),
        "Invalid or stale shortcut edit accepted",
    )?;
    require(
        fs::read(source)? == before,
        "Rejected shortcut edit changed authoritative source",
    )
}
