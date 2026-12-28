use super::*;
pub(super) fn parse_args() -> Result<(PathBuf, PathBuf)> {
    let mut launcher = None;
    let mut assets = None;
    let mut args = env::args_os().skip(1);
    while let Some(key) = args.next() {
        let value = PathBuf::from(args.next().ok_or("Missing fixture option value")?);
        match key.to_str() {
            Some("--launcher") => launcher = Some(value),
            Some("--assets") => assets = Some(value),
            _ => return Err(fail("Unknown input pane option")),
        }
    }
    Ok((
        launcher.ok_or("Missing launcher")?,
        assets.ok_or("Missing assets")?,
    ))
}
pub(super) fn launcher_environment(
    launcher: &Path,
    root: &Path,
) -> Result<BTreeMap<String, String>> {
    let mut setup = env::vars().collect::<BTreeMap<_, _>>();
    setup.insert("HOME".into(), root.display().to_string());
    setup.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    for name in ["CONFIG", "STATE", "CACHE", "DATA"] {
        setup.insert(
            format!("XDG_{name}_HOME"),
            root.join(name.to_lowercase()).display().to_string(),
        );
    }
    for name in [
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        setup.remove(name);
    }
    let output = Command::new(launcher)
        .arg("--print-env0")
        .env_clear()
        .envs(&setup)
        .output()?;
    if !output.status.success() {
        return Err(fail(
            "Installed shell launcher did not export fixture environment",
        ));
    }
    for entry in output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
    {
        let Some(split) = entry.iter().position(|byte| *byte == b'=') else {
            continue;
        };
        setup.insert(
            String::from_utf8(entry[..split].to_vec())?,
            String::from_utf8(entry[split + 1..].to_vec())?,
        );
    }
    Ok(setup)
}
