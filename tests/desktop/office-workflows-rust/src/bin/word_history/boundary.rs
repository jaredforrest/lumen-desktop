use super::*;
pub(super) fn options() -> Result<Options> {
    let mut writer = None;
    let mut output = None;
    let mut inside = false;
    let mut capacity = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--writer") => writer = Some(PathBuf::from(args.next().ok_or("Missing writer")?)),
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("Missing output")?)),
            Some("--inside") => inside = true,
            Some("--capacity-probe") => capacity = true,
            _ => return Err(error("Unknown history fixture option")),
        }
    }
    Ok(Options {
        writer: writer.ok_or("--writer required")?,
        output: output.ok_or("--output required")?,
        inside,
        capacity,
    })
}
pub(super) fn outer(mut o: Options) -> Result<()> {
    prepare(&mut o)?;
    let source = env::current_dir()?.canonicalize()?;
    let exe = env::current_exe()?;
    let frozen = lumen_application_isolation::provenance::FrozenSource::new(
        &source,
        &source.join("tests/desktop/office-workflows-rust/src/bin/word-durable-history.rs"),
        &[o.writer.clone(), exe.clone()],
    )
    .map_err(|e| error(e.to_string()))?;
    let exe = if exe.starts_with(&source) {
        Path::new("/source").join(exe.strip_prefix(&source)?)
    } else {
        exe
    };
    let mut command = Command::new("lumen-application-isolation");
    command
        .args(["run", "--source"])
        .arg(&source)
        .arg("--output")
        .arg(&o.output)
        .arg("--")
        .arg(exe)
        .arg("--inside")
        .arg("--writer")
        .arg(&o.writer)
        .arg("--output")
        .arg("/artifacts");
    if o.capacity {
        command.arg("--capacity-probe");
    }
    let status = command.status();
    frozen
        .finish(
            &o.output,
            status.as_ref().ok().and_then(|s| s.code()).unwrap_or(1),
        )
        .map_err(|e| error(e.to_string()))?;
    return ensure(status?.success(), "Isolated history fixture failed");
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

fn prepare(o: &mut Options) -> Result<()> {
    o.writer = o.writer.canonicalize()?;
    ensure(
        o.writer.starts_with("/nix/store") && o.writer.is_file(),
        "Pinned installed writer required",
    )?;
    if !o.output.is_absolute() {
        o.output = env::current_dir()?.join(&o.output);
    }
    fs::create_dir(&o.output)?;
    fs::set_permissions(&o.output, fs::Permissions::from_mode(0o700))?;
    Ok(())
}
