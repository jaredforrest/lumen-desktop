use super::*;
pub(super) fn immutable(path: &Path) -> Result<PathBuf> {
    let canonical = fs::canonicalize(path)?;
    require(
        canonical.starts_with("/nix/store") && canonical.is_file(),
        "Pinned executable required",
    )?;
    Ok(path.to_path_buf())
}
pub(super) fn program(name: &str, values: &BTreeMap<String, String>) -> Result<PathBuf> {
    for folder in env::split_paths(&OsString::from(
        values.get("PATH").ok_or("Packaged PATH missing")?,
    )) {
        let path = folder.join(name);
        if path.is_file() {
            return immutable(&path);
        }
    }
    Err(fail(format!("{name} unavailable in packaged PATH")))
}
pub(super) fn launcher_environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let result = Command::new(launcher).arg("--print-env0").output()?;
    require(
        result.status.success(),
        "Packaged shell environment unavailable",
    )?;
    let mut values = BTreeMap::new();
    for part in result
        .stdout
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
    {
        if let Some((key, value)) = std::str::from_utf8(part)?.split_once('=') {
            values.insert(key.into(), value.into());
        }
    }
    require(values.contains_key("PATH"), "Packaged PATH missing")?;
    Ok(values)
}
pub(super) fn options() -> Result<Options> {
    let mut launcher = None;
    let mut sway = None;
    let mut appearance = None;
    let mut output = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => sway = Some(PathBuf::from(args.next().ok_or("Missing sway")?)),
            Some("--appearance") => {
                appearance = Some(PathBuf::from(
                    args.next().ok_or("Missing appearance runtime")?,
                ))
            }
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("Missing output")?)),
            _ => return Err(fail("Unknown live appearance fixture option")),
        }
    }
    Ok(Options {
        launcher: launcher.ok_or("--launcher required")?,
        sway: sway.ok_or("--sway required")?,
        appearance: appearance.ok_or("--appearance required")?,
        output: output.ok_or("--output required")?,
    })
}
