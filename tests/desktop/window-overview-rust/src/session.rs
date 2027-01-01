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
    let path = values.get("PATH").ok_or("Packaged PATH missing")?;
    if let Some(candidate) = env::split_paths(path)
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
    {
        return immutable(&candidate);
    }
    Err(fail(format!("{name} unavailable in packaged PATH")))
}
pub(super) fn launcher_environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let result = Command::new(launcher).arg("--print-env0").output()?;
    require(
        result.status.success(),
        "Packaged shell environment unavailable",
    )?;
    let values = isolated::parse(&result.stdout)?;
    require(values.contains_key("PATH"), "Packaged PATH missing")?;
    Ok(values)
}
pub(super) fn options() -> Result<Options> {
    let mut launcher = None;
    let mut sway = None;
    let mut output = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => sway = Some(PathBuf::from(args.next().ok_or("Missing sway")?)),
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("Missing output")?)),
            _ => return Err(fail("Unknown overview fixture option")),
        }
    }
    Ok(Options {
        launcher: launcher.ok_or("--launcher required")?,
        sway: sway.ok_or("--sway required")?,
        output: output.ok_or("--output required")?,
    })
}
