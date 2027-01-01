use super::*;

fn next_path(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
    message: &str,
) -> Result<PathBuf> {
    Ok(PathBuf::from(
        args.next().ok_or_else(|| error(message.to_owned()))?,
    ))
}
pub(super) fn options() -> Result<Options> {
    let mut writer = None;
    let mut sheet = None;
    let mut slides = None;
    let mut pdf_tools = None;
    let mut output = None;
    let mut inside = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--writer") => writer = Some(next_path(&mut args, "Missing writer")?),
            Some("--sheet") => sheet = Some(next_path(&mut args, "Missing sheet")?),
            Some("--slides") => slides = Some(next_path(&mut args, "Missing slides")?),
            Some("--pdf-tools") => pdf_tools = Some(next_path(&mut args, "Missing PDF tools")?),
            Some("--output") => output = Some(next_path(&mut args, "Missing output")?),
            Some("--inside") => inside = true,
            _ => return Err(error(format!("Unknown option: {}", arg.to_string_lossy()))),
        }
    }
    required_options([writer, sheet, slides], pdf_tools, output, inside)
}
fn required_options(
    [writer, sheet, slides]: [Option<PathBuf>; 3],
    pdf_tools: Option<PathBuf>,
    output: Option<PathBuf>,
    inside: bool,
) -> Result<Options> {
    Ok(Options {
        writer: writer.ok_or("--writer required")?,
        sheet: sheet.ok_or("--sheet required")?,
        slides: slides.ok_or("--slides required")?,
        pdf_tools: pdf_tools.ok_or("--pdf-tools required")?,
        output: output.ok_or("--output required")?,
        inside,
    })
}
fn pinned(path: &Path) -> Result<PathBuf> {
    let path = path.canonicalize()?;
    ensure(
        path.starts_with("/nix/store") && path.is_file(),
        "Pinned installed executable required",
    )?;
    Ok(path)
}
fn inner_path(source: &Path) -> Result<PathBuf> {
    let exe = env::current_exe()?;
    let inside = if exe.starts_with(&source) {
        Path::new("/source").join(exe.strip_prefix(&source)?)
    } else {
        exe
    };
    Ok(inside)
}
pub(super) fn outer(mut o: Options) -> Result<()> {
    o.writer = pinned(&o.writer)?;
    o.sheet = pinned(&o.sheet)?;
    o.slides = pinned(&o.slides)?;
    let pdfinfo = pinned(&o.pdf_tools.join("bin/pdfinfo"))?;
    let pdftotext = pinned(&o.pdf_tools.join("bin/pdftotext"))?;
    fs::create_dir(&o.output)?;
    fs::set_permissions(&o.output, fs::Permissions::from_mode(0o700))?;
    let source = env::current_dir()?.canonicalize()?;
    let inside = inner_path(&source)?;
    let mut command = Command::new("lumen-application-isolation");
    command
        .args(["run", "--source"])
        .arg(&source)
        .arg("--output")
        .arg(&o.output)
        .arg("--");
    command
        .arg(inside)
        .arg("--inside")
        .arg("--writer")
        .arg(&o.writer)
        .arg("--sheet")
        .arg(&o.sheet)
        .arg("--slides")
        .arg(&o.slides);
    command
        .arg("--pdf-tools")
        .arg(
            pdfinfo
                .parent()
                .ok_or("PDF tools bin")?
                .parent()
                .ok_or("PDF tools root")?,
        )
        .arg("--output")
        .arg("/artifacts");
    let status = command.status()?;
    ensure(
        status.success(),
        format!("Document capabilities fixture failed: {status}"),
    )?;
    let _ = pdftotext;
    Ok(())
}
