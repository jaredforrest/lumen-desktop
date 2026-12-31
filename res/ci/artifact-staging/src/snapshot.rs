use super::traversal::{read_names, walk};
use super::{
    Limits, MetadataExt, OpenOptionsExt, OsStrExt, Path, Report, Result, destination_parent,
    fs, io, matches, patterns,
};
pub(super) fn stage(root: &Path, includes: &str, output: &Path, limits: Limits) -> Result<Report> {
    let policy = patterns(includes)?;
    let root = root.canonicalize()?;
    let (parent, output) = destination_parent(&root, output)?;
    fs::create_dir_all(&parent)?;
    if fs::symlink_metadata(&output).is_ok() {
        return Err("Artifact staging output already exists".into());
    }
    let temporary = parent.join(format!(".lumen-artifact-stage-{}", std::process::id()));
    fs::create_dir(&temporary)?;
    let result = collect(&root, &policy, includes, &temporary, &output, limits);
    if result.is_err() {
        let _ = fs::remove_dir_all(temporary);
    }
    result
}
fn collect(
    root: &Path,
    policy: &[&str],
    includes: &str,
    temporary: &Path,
    output: &Path,
    limits: Limits,
) -> Result<Report> {
    let mut report = Report {
        metadata_bytes: includes.len() as u64 + 512,
        ..Report::default()
    };
    if report.metadata_bytes > limits.bytes {
        return Err("Artifact manifest byte budget exceeded".into());
    }
    let artifacts = root.join("artifacts");
    match fs::symlink_metadata(&artifacts) {
        Ok(meta) if meta.file_type().is_dir() => {
            copy_selected(&artifacts, &meta, policy, temporary, limits, &mut report)?;
        }
        Ok(_) => return Err("Original artifacts root is not a real directory".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    if report.files == 0 {
        return Err(format!(
            "No regular fixture evidence selected ({} special entries omitted)",
            report.skipped.len()
        )
        .into());
    }
    write_manifest(temporary, includes, limits, &report)?;
    fs::rename(temporary, output)?;
    Ok(report)
}
fn copy_selected(
    artifacts: &Path,
    meta: &fs::Metadata,
    policy: &[&str],
    temporary: &Path,
    limits: Limits,
    report: &mut Report,
) -> Result<()> {
    let directory = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(artifacts)?;
    let current = directory.metadata()?;
    if current.dev() != meta.dev() || current.ino() != meta.ino() {
        return Err("Artifact root changed during staging".into());
    }
    for name in read_names(&directory, limits, report)? {
        if policy
            .iter()
            .any(|pattern| matches(name.as_bytes(), pattern))
        {
            walk(
                &directory,
                &name,
                &Path::new("artifacts").join(&name),
                temporary,
                limits,
                report,
                0,
            )?;
        }
    }
    Ok(())
}
fn write_manifest(temporary: &Path, includes: &str, limits: Limits, report: &Report) -> Result<()> {
    let text = format!(
        "Regular files: {}\nBytes: {}\nSkipped entries (type, repository-relative path; links never followed):\n{}\n",
        report.files,
        report.bytes,
        report.skipped.join("\n")
    );
    if report.files + 2 > limits.files
        || (text.len() as u64).saturating_add(includes.len() as u64)
            > limits.bytes.saturating_sub(report.bytes)
    {
        return Err("Artifact manifest file/byte budget exceeded".into());
    }
    fs::write(temporary.join("artifact-staging-manifest.txt"), text)?;
    fs::write(temporary.join("artifact-includes.txt"), includes)?;
    Ok(())
}
