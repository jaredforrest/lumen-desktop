use super::*;
pub(super) struct Options {
    pub quickshell: PathBuf,
    pub source: PathBuf,
    pub output: PathBuf,
    pub font: PathBuf,
}
pub(super) fn parse() -> Result<Options> {
    let mut quickshell = None;
    let mut source = None;
    let mut output = None;
    let mut font = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = PathBuf::from(args.next().ok_or("Missing option value")?);
        match arg.as_str() {
            "--quickshell" => quickshell = Some(immutable(value)?),
            "--fontconfig" => font = Some(immutable(value)?),
            "--source" => source = Some(value.canonicalize()?),
            "--output" => output = Some(value),
            _ => return Err("Unknown coverage fixture option".into()),
        }
    }
    let quickshell = quickshell.ok_or("--quickshell required")?;
    let source = source.ok_or("--source required")?;
    let output = output.ok_or("--output required")?;
    if !output.is_absolute() {
        return Err("Absolute fresh output path required".into());
    }
    let font = font.ok_or("--fontconfig required")?;
    Ok(Options {
        quickshell,
        source,
        output,
        font,
    })
}
