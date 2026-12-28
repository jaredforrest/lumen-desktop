use super::*;
pub(super) fn actions(items: &[(String, Value)]) -> Vec<String> {
    items
        .iter()
        .flat_map(|(name, data)| ["--cmd".to_owned(), format!("{name}={data}")])
        .collect()
}
pub(super) fn invoke(
    tool: &Path,
    args: &[String],
    out: &Path,
    label: &str,
) -> Result<std::process::Output> {
    let mut child = Command::new(tool)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let deadline = if label.ends_with("-fifo") { 5 } else { 60 };
    if child.wait_timeout(Duration::from_secs(deadline))?.is_none() {
        child.kill()?;
        let _ = child.wait_with_output();
        return Err(error(format!("{label} exceeded provider deadline")));
    }
    let result = child.wait_with_output()?;
    fs::write(out.join(format!("{label}.stdout")), &result.stdout)?;
    fs::write(out.join(format!("{label}.stderr")), &result.stderr)?;
    Ok(result)
}
pub(super) fn run_args(
    actions: &[(String, Value)],
    save: &Path,
    flag: &str,
    source: Option<&Path>,
    source_flag: &str,
) -> Vec<String> {
    let mut args = vec!["run".to_owned()];
    if let Some(source) = source {
        args.extend([source_flag.to_owned(), source.display().to_string()]);
    }
    args.extend(self::actions(actions));
    args.extend([flag.to_owned(), save.display().to_string()]);
    args
}
pub(super) fn package_contains(path: &Path, main: &str, marker: &str) -> Result<()> {
    let mut zip = ZipArchive::new(File::open(path)?)?;
    ensure(
        zip.len() < 4096 && zip.by_name(main).is_ok(),
        "Expected bounded package and main part",
    )?;
    let mut size = 0_u64;
    let mut text = String::new();
    for index in 0..zip.len() {
        let mut part = zip.by_index(index)?;
        size += part.size();
        ensure(size < 64 * 1024 * 1024, "Package exceeds fixture budget")?;
        if part.name().ends_with(".xml") {
            let mut xml = String::new();
            part.read_to_string(&mut xml)?;
            let doc = roxmltree::Document::parse(&xml)?;
            for node in doc.descendants().filter(|n| n.is_text()) {
                text.push_str(node.text().unwrap_or(""));
            }
        }
    }
    ensure(text.contains(marker), "Edited marker absent from package")
}
