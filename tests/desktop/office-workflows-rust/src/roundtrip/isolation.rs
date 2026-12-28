use super::*;

fn immutable_executable(path: &Path) -> Result<PathBuf> {
    let path = path.canonicalize()?;
    ensure(
        path.starts_with("/nix/store") && path.is_file(),
        "Use exact pinned installed tools",
    )?;
    Ok(path)
}
fn validate_tools(options: &Options) -> Result<()> {
    for binary in [
        &options.writer,
        &options.sheet,
        &options.slides,
        &options.pdf_tool("pdfinfo"),
        &options.pdf_tool("pdftotext"),
        &options.pdf_tool("pdftoppm"),
    ] {
        immutable_executable(binary)?;
    }
    Ok(())
}
pub(super) fn outer(mut options: Options) -> Result<()> {
    fs::create_dir(&options.output)?;
    fs::set_permissions(&options.output, fs::Permissions::from_mode(0o700))?;
    options.source = options.source.canonicalize()?;
    let sha = revision(&options.source)?;
    validate_tools(&options)?;
    let current = env::current_exe()?;
    let executable = if current.starts_with(&options.source) {
        Path::new("/source").join(current.strip_prefix(&options.source)?)
    } else {
        current
    };
    let boundary = env::var_os("PATH")
        .and_then(|value| {
            env::split_paths(&value)
                .map(|dir| dir.join("lumen-application-isolation"))
                .find(|path| path.is_file())
        })
        .ok_or("Pinned Rust application isolation launcher required")?;
    let status = Command::new(boundary)
        .arg("run")
        .arg("--source")
        .arg(&options.source)
        .arg("--output")
        .arg(&options.output)
        .arg("--")
        .arg(executable)
        .args([
            "--inside",
            "--writer",
            options.writer.to_str().ok_or("Writer path")?,
            "--sheet",
            options.sheet.to_str().ok_or("Sheet path")?,
            "--slides",
            options.slides.to_str().ok_or("Slides path")?,
            "--pdf-tools",
            options.pdf_tools.to_str().ok_or("PDF tool path")?,
            "--output",
            "/artifacts",
            "--source-sha",
            &sha,
        ])
        .status()?;
    ensure(
        status.success(),
        format!("Installed office workflow failed: {status}"),
    )
}
fn revision(source: &Path) -> Result<String> {
    command_str(
        Path::new("git"),
        &[
            "-C",
            source.to_str().ok_or("Source path")?,
            "rev-parse",
            "HEAD",
        ],
    )
}
