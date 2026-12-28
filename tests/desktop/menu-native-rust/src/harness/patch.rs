use super::*;
pub(super) fn replace_text(source: &str, original: &str, replacement: &str) -> Result<String> {
    require(
        source.matches(original).count() == 1,
        format!("Fixture instrumentation boundary changed: {original}"),
    )?;
    Ok(source.replacen(original, replacement, 1))
}
pub(super) fn replace_once(path: &Path, original: &str, replacement: &str) -> Result<()> {
    let source = fs::read_to_string(path)?;
    fs::write(path, replace_text(&source, original, replacement)?)?;
    Ok(())
}
