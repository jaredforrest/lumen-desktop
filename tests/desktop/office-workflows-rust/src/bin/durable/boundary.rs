use super::*;
pub(super) fn outer(mut o: Options) -> Result<()> {
    o.writer = o.writer.canonicalize()?;
    ensure(
        o.writer.starts_with("/nix/store") && o.writer.is_file(),
        "Pinned installed provider required",
    )?;
    if !o.output.is_absolute() {
        o.output = env::current_dir()?.join(&o.output);
    }
    fs::create_dir(&o.output)?;
    fs::set_permissions(&o.output, fs::Permissions::from_mode(0o700))?;
    let source = env::current_dir()?.canonicalize()?;
    let exe = env::current_exe()?;
    let frozen = lumen_application_isolation::provenance::FrozenSource::new(
        &source,
        &source.join("tests/desktop/office-workflows-rust/src/bin/provider-durable-history.rs"),
        &[o.writer.clone(), exe.clone()],
    )
    .map_err(|e| error(e.to_string()))?;
    let exe = if exe.starts_with(&source) {
        Path::new("/source").join(exe.strip_prefix(&source)?)
    } else {
        exe
    };
    let status = Command::new("lumen-application-isolation")
        .args(["run", "--source"])
        .arg(&source)
        .arg("--output")
        .arg(&o.output)
        .arg("--")
        .arg(exe)
        .arg("--inside")
        .arg("--app")
        .arg(&o.app)
        .arg("--provider-cli")
        .arg(&o.writer)
        .arg("--output")
        .arg("/artifacts")
        .status();
    frozen
        .finish(
            &o.output,
            status.as_ref().ok().and_then(|s| s.code()).unwrap_or(1),
        )
        .map_err(|e| error(e.to_string()))?;
    return ensure(
        status?.success(),
        "Isolated provider history fixture failed",
    );
}
pub(super) fn verify_logs(o: &Options) -> Result<()> {
    for entry in fs::read_dir(&o.output)? {
        let path = entry?.path();
        if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("provider-"))
        {
            let log = fs::read_to_string(path)?;
            ensure(
                !["warning:", "ResourceWarning", "Exception ignored"]
                    .iter()
                    .any(|word| log.contains(word)),
                "Provider warning emitted",
            )?;
        }
    }
    Ok(())
}

pub(super) fn options() -> Result<Options> {
    let mut writer = None;
    let mut output = None;
    let mut inside = false;
    let mut app = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--provider-cli") | Some("--providerCLI") => {
                writer = Some(PathBuf::from(args.next().ok_or("Missing provider")?))
            }
            Some("--app") => {
                app = Some(
                    args.next()
                        .ok_or("Missing app")?
                        .to_str()
                        .ok_or("App must be UTF-8")?
                        .to_owned(),
                )
            }
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("Missing output")?)),
            Some("--inside") => inside = true,
            _ => return Err(error("Unknown history fixture option")),
        }
    }
    Ok(Options {
        writer: writer.ok_or("--provider-cli required")?,
        output: output.ok_or("--output required")?,
        inside,
        app: app
            .filter(|app| matches!(app.as_str(), "sheet" | "slides"))
            .ok_or("--app sheet|slides required")?,
    })
}
